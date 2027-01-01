//! A port of a remote on this machine's loopback, through a connection of its own.
//!
//! The connection is opened without any forward: those from the user's config would open with it.
//! It shares itself through a socket, over which this one forward is added. That also says whether
//! the port is open, which `-L` only tells by ending.

use super::{failure, loopback_host, Attempt, Done};
use crate::error::{AppError, AppResult};
use crate::models::{Remote, RemotePort, TunnelProvider, TunnelStatus};
use crate::platform;
use crate::services::free_port::{first_free, is_bound};
use crate::services::remote::connection::WAIT;
use crate::services::remote::script::{read_only, Sections};
use crate::services::remote::ssh::{self, Via};
use crate::services::runtime::Runtime;
use crate::services::tunnels::types::{ToolCommand, Update};
use std::ffi::OsString;
use std::net::IpAddr;
use std::path::Path;
use std::time::{Duration, Instant};

const OPEN_TIMEOUT: Duration = Duration::from_secs(15);
const ASK_TIMEOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);
/// Something else may take the port that was free a moment ago.
const TRIES: usize = 3;
/// Only an administrator may listen below.
const MIN_PORT: u16 = 1024;

/// Where the server finds the port, as `-L` takes it.
fn host_of(port: &RemotePort) -> AppResult<String> {
    if loopback_host(port).is_some() {
        return Ok("localhost".into());
    }
    let mut addresses = port.addresses.iter().filter_map(|a| a.parse().ok());
    match addresses.next().map(|ip: IpAddr| ip.to_canonical()) {
        Some(IpAddr::V4(ip)) => Ok(ip.to_string()),
        Some(IpAddr::V6(ip)) => Ok(format!("[{ip}]")),
        None => Err(AppError::InvalidInput(format!(
            "Port {} listens on an address that can't be reached",
            port.port
        ))),
    }
}

/// Adds one forward to the connection behind `socket`. Without a config: this call would ask for the
/// forwards in it too.
fn forward_args(socket: &Path, local: u16, host: &str, port: u16, target: &str) -> Vec<OsString> {
    vec![
        "-F".into(),
        "/dev/null".into(),
        "-S".into(),
        socket.into(),
        "-O".into(),
        "forward".into(),
        "-L".into(),
        format!("127.0.0.1:{local}:{host}:{port}").into(),
        "--".into(),
        target.into(),
    ]
}

fn taken(port: u16) -> AppError {
    AppError::InvalidInput(format!("Port {port} is taken on this computer"))
}

impl Runtime {
    pub(super) fn forward_port(
        &self,
        remote: &Remote,
        port: &RemotePort,
        wanted: Option<u16>,
    ) -> Attempt {
        match wanted {
            Some(local) if local < MIN_PORT => {
                return Err(AppError::InvalidInput(format!(
                    "Choose a port from {MIN_PORT} to {}",
                    u16::MAX
                ))
                .into());
            }
            Some(local) if is_bound(local) => return Err(taken(local).into()),
            _ => {}
        }
        let host = host_of(port)?;
        let (serial, id) = self.list_run(remote, TunnelProvider::SshForward, None, |run| {
            run.origin = Some(format!("http://{host}:{}", port.port));
            run.local_port = Some(port.port);
        })?;
        match self.open_forward(serial, remote, &host, port.port, wanted) {
            Ok(url) => Ok(Done::well(id, Some(url))),
            Err(err) => {
                self.tunnels.discard(serial);
                Err(err.into())
            }
        }
    }

    fn open_forward(
        &self,
        serial: u64,
        remote: &Remote,
        host: &str,
        port: u16,
        wanted: Option<u16>,
    ) -> AppResult<String> {
        let ssh = self.remotes.paths().ssh;
        let ssh = ssh.ok_or_else(|| {
            AppError::ToolUnavailable("The `ssh` command was not found.".to_string())
        })?;
        let socket = self.remotes.connections.new_socket()?;
        let connection = ToolCommand {
            program: ssh.clone(),
            args: ssh::arguments(&remote.target, Via::Share(&socket), WAIT),
            env: Vec::new(),
            // Held open, so that the connection ends when LocalDeck does.
            input: Some(Vec::new()),
        };
        self.tunnels.start(serial, &connection)?;
        let opened = self
            .await_connection(serial, &socket, &remote.target)
            .and_then(|()| self.expect_same_machine(&ssh, remote, &socket))
            .and_then(|()| add_forward(&ssh, &socket, remote, host, port, wanted));
        // Nothing else has to be able to use this connection.
        let _ = std::fs::remove_file(&socket);
        let url = format!("http://localhost:{}", opened?);
        self.tunnels
            .tell(serial, [Update::Url(url.clone()), Update::Connected(0)]);
        // It may have been stopped or lost at the last moment.
        self.check_run(serial).map(|()| url)
    }

    /// `ssh` listens at the socket once it has signed in.
    fn await_connection(&self, serial: u64, socket: &Path, target: &str) -> AppResult<()> {
        let deadline = Instant::now() + OPEN_TIMEOUT;
        while !socket.exists() {
            self.check_run(serial)?;
            if Instant::now() >= deadline {
                return Err(ssh::no_answer(target).into());
            }
            std::thread::sleep(POLL);
        }
        Ok(())
    }

    /// Whether the run is still wanted and has not ended.
    fn check_run(&self, serial: u64) -> AppResult<()> {
        let now = Duration::ZERO;
        let found = self.tunnels.wait_for(now, |state| {
            let run = state.runs.iter().find(|run| run.serial == serial)?;
            Some(match run.status() {
                TunnelStatus::Failed => Err(failure(run)),
                TunnelStatus::Stopping => Err(AppError::Cancelled),
                _ => Ok(()),
            })
        });
        found.unwrap_or(Err(AppError::Cancelled))
    }

    /// An address may lead to another machine than a moment ago.
    fn expect_same_machine(&self, ssh: &Path, remote: &Remote, socket: &Path) -> AppResult<()> {
        const MARK: &str = "forward";
        let script = read_only("echo \"$mark identity\"; identity");
        let command = format!("sh -c '{script}' localdeck {MARK}");
        let args = ssh::arguments(&remote.target, Via::Shared(socket), &command);
        let output = platform::tool_output(ssh, &args, &[], ASK_TIMEOUT)?;
        let sections = Sections::parse(&output.stdout, MARK);
        match sections.first("identity") {
            Some(identity) => self.check_identity(remote.id, identity),
            None => Err(ssh::failure(&output, &remote.target).into()),
        }
    }
}

/// Returns the port it is open at.
fn add_forward(
    ssh: &Path,
    socket: &Path,
    remote: &Remote,
    host: &str,
    port: u16,
    wanted: Option<u16>,
) -> AppResult<u16> {
    let mut tries = 0;
    loop {
        tries += 1;
        let local = wanted.map_or_else(|| first_free(port, is_bound), Ok)?;
        let args = forward_args(socket, local, host, port, &remote.target);
        let output = platform::tool_output(ssh, &args, &[], ASK_TIMEOUT)?;
        if output.success {
            return Ok(local);
        }
        match is_bound(local) {
            true if wanted.is_none() && tries < TRIES => {}
            true => return Err(taken(local)),
            false => return Err(ssh::failure(&output, &remote.target).into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::port;
    use super::*;

    #[test]
    fn a_forward_listens_on_the_loopback_only_and_leads_to_where_the_port_is() {
        for (addresses, host) in [
            (&["127.0.0.1"][..], "localhost"),
            (&["::1"], "localhost"),
            (&["127.0.0.53"], "127.0.0.53"),
            (&["10.0.0.5", "fd00::1"], "10.0.0.5"),
            (&["fd00::1"], "[fd00::1]"),
        ] {
            assert_eq!(host_of(&port(80, addresses)).unwrap(), host);
        }
        // What a server calls an address must not become a part of the forward.
        assert!(host_of(&port(80, &["evil:22:x", ""])).is_err());

        let args = forward_args(Path::new("/tmp/s"), 8080, "[fd00::1]", 80, "web");
        let args: Vec<_> = args.iter().map(|arg| arg.to_str().unwrap()).collect();
        assert_eq!(
            args.join(" "),
            "-F /dev/null -S /tmp/s -O forward -L 127.0.0.1:8080:[fd00::1]:80 -- web"
        );
    }
}
