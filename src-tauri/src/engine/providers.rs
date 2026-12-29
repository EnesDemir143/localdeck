//! `sysinfo` / `netstat2` backed providers. All third-party types stop here.

use super::raw::{ProcessProvider, RawProcess, RawSocket, SocketProvider, SocketScan};
use crate::error::{AppError, AppResult};
use netstat2::{
    iterate_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState,
};
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

pub struct SysinfoProcessProvider {
    system: System,
    /// The program each process ran when sysinfo named it. It never changes the name again.
    named_after: HashMap<Pid, PathBuf>,
}

impl SysinfoProcessProvider {
    pub fn new() -> Self {
        Self {
            system: System::new(),
            named_after: HashMap::new(),
        }
    }

    /// What is known already is read anew: start scripts and version managers move to another folder
    /// and turn into another program (`exec`).
    fn refresh_kind() -> ProcessRefreshKind {
        ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::Always)
            .with_cmd(UpdateKind::Always)
            .with_cwd(UpdateKind::Always)
            .without_tasks()
    }
}

impl Default for SysinfoProcessProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessProvider for SysinfoProcessProvider {
    fn snapshot(&mut self) -> AppResult<Vec<RawProcess>> {
        self.system
            .refresh_processes_specifics(ProcessesToUpdate::All, true, Self::refresh_kind());
        let known = self.system.processes();
        self.named_after.retain(|pid, _| known.contains_key(pid));
        let processes = known
            .iter()
            .map(|(pid, process)| {
                let executable = process.exe().map(|p| p.to_path_buf());
                let args = own_args(
                    process
                        .cmd()
                        .iter()
                        .map(|a| a.to_string_lossy().to_string())
                        .collect(),
                );
                let cwd = process.cwd().map(|p| p.to_path_buf());
                let start = process.start_time();
                let turned = process.exe().filter(|exe| {
                    let first = self.named_after.entry(*pid);
                    first.or_insert_with(|| exe.to_path_buf()).as_path() != *exe
                });
                let name = turned.and_then(Path::file_name).unwrap_or(process.name());
                RawProcess {
                    pid: pid.as_u32(),
                    parent_pid: process.parent().map(|p| p.as_u32()),
                    name: name.to_string_lossy().to_string(),
                    access: RawProcess::access_from(
                        executable.is_some(),
                        !args.is_empty(),
                        cwd.is_some(),
                    ),
                    executable,
                    args,
                    cwd,
                    cpu_usage: process.cpu_usage(),
                    memory_bytes: process.memory(),
                    started_at: (start > 0).then(|| (start as i64).saturating_mul(1000)),
                }
            })
            .collect();
        Ok(processes)
    }
}

pub struct NetstatSocketProvider;

impl SocketProvider for NetstatSocketProvider {
    fn listening_sockets(&mut self) -> AppResult<SocketScan> {
        let iter = iterate_sockets_info(
            AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6,
            ProtocolFlags::TCP,
        )
        .map_err(|e| AppError::PortScanFailed(e.to_string()))?;

        // Some platforms report one row per (pid, fd); merge PIDs per endpoint.
        let mut merged: BTreeMap<(IpAddr, u16), Vec<u32>> = BTreeMap::new();
        let mut skipped = 0u32;
        for item in iter {
            let socket = match item {
                Ok(socket) => socket,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };
            let ProtocolSocketInfo::Tcp(tcp) = socket.protocol_socket_info else {
                continue;
            };
            if tcp.state != TcpState::Listen {
                continue;
            }
            let pids = merged.entry((tcp.local_addr, tcp.local_port)).or_default();
            for pid in socket.associated_pids {
                if !pids.contains(&pid) {
                    pids.push(pid);
                }
            }
        }
        let sockets = merged
            .into_iter()
            .map(|((address, port), mut pids)| {
                pids.sort_unstable();
                RawSocket {
                    address,
                    port,
                    pids,
                }
            })
            .collect();
        Ok(SocketScan { sockets, skipped })
    }
}

/// A process that renames itself (npm does: `npm run dev`) writes the title over its arguments; what
/// the OS then reports as the remaining ones is its environment, secrets included. Such a title has
/// spaces but, unlike a program path with spaces, is not absolute.
fn own_args(mut args: Vec<String>) -> Vec<String> {
    if args
        .first()
        .is_some_and(|title| title.contains(' ') && !title.starts_with('/'))
    {
        args.truncate(1);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::tooling::is_shell;
    use std::io::Write;
    use std::net::TcpListener;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    fn args(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| part.to_string()).collect()
    }

    #[test]
    fn a_renamed_process_never_reports_its_environment_as_arguments() {
        let renamed = args(&["npm run dev", "MANPATH=:/usr/share/man", "API_KEY=x"]);
        assert_eq!(own_args(renamed), args(&["npm run dev"]));
        for untouched in [
            args(&["node", "server.js", "PORT=3000"]),
            args(&["/Applications/My App.app/Contents/MacOS/My App", "--flag"]),
            args(&[]),
        ] {
            assert_eq!(own_args(untouched.clone()), untouched);
        }
    }

    #[test]
    fn process_provider_sees_this_process_with_metadata() {
        let mut provider = SysinfoProcessProvider::new();
        let processes = provider.snapshot().unwrap();
        let me = processes
            .iter()
            .find(|p| p.pid == std::process::id())
            .expect("current process is listed");
        assert!(me.parent_pid.is_some());
        assert!(me.memory_bytes > 0);
        assert!(me.cwd.is_some(), "own cwd is readable");
        assert!(me.started_at.is_some());
    }

    #[test]
    fn a_process_that_turns_into_another_program_is_seen_as_that_one() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read line; cd /; exec sleep 30"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let pid = child.id();
        let mut provider = SysinfoProcessProvider::new();
        let mut look = || {
            let processes = provider.snapshot().unwrap();
            let seen = processes.into_iter().find(|process| process.pid == pid);
            seen.expect("still running")
        };
        let mut seen = look();
        assert!(is_shell(&seen));
        child.stdin.take().unwrap().write_all(b"\n").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while is_shell(&seen) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            seen = look();
        }
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!is_shell(&seen), "still {seen:?}");
        assert_eq!(seen.args, args(&["sleep", "30"]));
        assert_eq!(seen.cwd.as_deref(), Some(Path::new("/")));
    }

    #[test]
    fn socket_provider_attributes_a_real_listener_to_this_pid() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let scan = NetstatSocketProvider.listening_sockets().unwrap();
        let ours = scan
            .sockets
            .iter()
            .find(|s| s.port == port)
            .expect("listener is discovered");
        assert!(ours.pids.contains(&std::process::id()));
        drop(listener);
    }

    #[test]
    fn socket_provider_returns_only_listening_endpoints() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let _client = std::net::TcpStream::connect(addr).unwrap();
        let scan = NetstatSocketProvider.listening_sockets().unwrap();
        let matches = scan
            .sockets
            .iter()
            .filter(|s| s.port == addr.port())
            .count();
        assert_eq!(matches, 1, "established connections are not listed");
    }
}
