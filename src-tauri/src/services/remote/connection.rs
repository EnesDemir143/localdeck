//! One SSH connection per remote, shared by the calls that follow each other.
//!
//! Opening a connection takes most of a call's time. It is a child of LocalDeck that waits for its
//! input to end, so it also ends when LocalDeck is killed. Without calls it is closed after a while.

use super::ssh::{self, Failure, Via};
use crate::models::RemoteId;
use crate::platform::{self, Signal, ToolOutput};
use crate::services::runtime::lock;
use std::collections::HashMap;
use std::fs::DirBuilder;
use std::hash::{BuildHasher, RandomState};
use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

const OPEN_TIMEOUT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(20);
/// Longer than the time between two looks at a remote that is on screen.
const IDLE: Duration = Duration::from_secs(75);
/// At the same time over one connection. A server allows ten by default.
const MAX_CALLS: usize = 4;

/// Ends when its input does.
pub const WAIT: &str = "cat >/dev/null";

#[derive(Default)]
pub struct Connections {
    /// Only the user can enter it. Its path is short: a socket's may have about 100 characters.
    folder: Mutex<Option<PathBuf>>,
    links: Mutex<HashMap<RemoteId, Arc<Link>>>,
}

#[derive(Default)]
struct Link {
    open: Mutex<Option<Open>>,
    calls: Mutex<usize>,
    call_ended: Condvar,
}

struct Open {
    child: Child,
    socket: PathBuf,
    used: Instant,
}

impl Open {
    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None)) && self.socket.exists()
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // A reaped child's process group number may already have been reused.
        if matches!(self.child.try_wait(), Ok(None)) {
            platform::signal_tool(self.child.id(), Signal::Kill);
            let _ = self.child.wait();
        }
        let _ = std::fs::remove_file(&self.socket);
    }
}

/// The right to make a call; others wait while there are [`MAX_CALLS`].
pub struct Call {
    link: Arc<Link>,
    pub socket: PathBuf,
    /// The connection was there before this call, so it may have died unnoticed.
    pub reused: bool,
}

impl Drop for Call {
    fn drop(&mut self) {
        *lock(&self.link.calls) -= 1;
        self.link.call_ended.notify_one();
        if let Some(open) = &mut *lock(&self.link.open) {
            open.used = Instant::now();
        }
    }
}

impl Connections {
    /// Waits for a free place, and for the connection if there is none yet.
    pub fn call(&self, ssh: &Path, id: RemoteId, target: &str) -> Result<Call, Failure> {
        let link = lock(&self.links).entry(id).or_default().clone();
        {
            let calls = lock(&link.calls);
            let mut calls = link
                .call_ended
                .wait_while(calls, |calls| *calls >= MAX_CALLS)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *calls += 1;
        }
        let mut call = Call {
            link: link.clone(),
            socket: PathBuf::new(),
            reused: true,
        };
        let mut open = lock(&link.open);
        if !open.as_mut().is_some_and(Open::is_alive) {
            *open = None;
            let connection = self.connect(ssh, target)?;
            close_when_idle(&link, connection.child.id());
            *open = Some(connection);
            call.reused = false;
        }
        if let Some(open) = &mut *open {
            open.used = Instant::now();
            call.socket = open.socket.clone();
        }
        Ok(call)
    }

    /// Forgets the connection, so that the next call opens a new one.
    pub fn close(&self, id: RemoteId) {
        let link = lock(&self.links).get(&id).cloned();
        if let Some(link) = link {
            *lock(&link.open) = None;
        }
    }

    pub fn close_all(&self) {
        let links: Vec<_> = lock(&self.links).drain().map(|(_, link)| link).collect();
        for link in links {
            *lock(&link.open) = None;
        }
        if let Some(folder) = lock(&self.folder).take() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    /// Where a connection can listen for calls. Nothing is there yet.
    pub fn new_socket(&self) -> Result<PathBuf, Failure> {
        let random = || RandomState::new().hash_one(());
        let mut folder = lock(&self.folder);
        if folder.as_ref().is_none_or(|folder| !folder.is_dir()) {
            let path = std::env::temp_dir().join(format!("localdeck-{:08x}", random() as u32));
            // Fails if someone else has made it, so nobody can have prepared it.
            DirBuilder::new().mode(0o700).create(&path).map_err(|err| {
                Failure::new(format!(
                    "A folder for the SSH connection couldn't be made: {err}"
                ))
            })?;
            *folder = Some(path);
        }
        let folder: MutexGuard<Option<PathBuf>> = folder;
        let folder = folder.as_deref().unwrap_or(Path::new("/"));
        Ok(folder.join(format!("{:08x}", random() as u32)))
    }

    fn connect(&self, ssh: &Path, target: &str) -> Result<Open, Failure> {
        let socket = self.new_socket()?;
        let args = ssh::arguments(target, Via::Share(&socket), WAIT);
        let child = platform::spawn_tool_with_input(ssh, &args, &[], b"")
            .map_err(|err| Failure::new(err.to_string()))?;
        let child = await_socket(child, &socket, target)?;
        Ok(Open {
            child,
            socket,
            used: Instant::now(),
        })
    }
}

/// Waits until `child` listens at `socket`, which `ssh` only does once it has signed in.
pub fn await_socket(mut child: Child, socket: &Path, target: &str) -> Result<Child, Failure> {
    let stdout = child.stdout.take();
    // Kept flowing, so that a server that talks a lot doesn't fill the pipe.
    thread::spawn(move || stdout.map(|mut pipe| std::io::copy(&mut pipe, &mut std::io::sink())));
    let stderr = child.stderr.take();
    let (send, said) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut text = Vec::new();
        if let Some(mut pipe) = stderr {
            let _ = pipe.by_ref().take(64 * 1024).read_to_end(&mut text);
            let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        }
        let _ = send.send(String::from_utf8_lossy(&text).into_owned());
    });
    let deadline = Instant::now() + OPEN_TIMEOUT;
    loop {
        if socket.exists() {
            return Ok(child);
        }
        let ended = !matches!(child.try_wait(), Ok(None));
        if ended || Instant::now() >= deadline {
            if !ended {
                platform::signal_tool(child.id(), Signal::Kill);
                let _ = child.wait();
                return Err(ssh::no_answer(target));
            }
            let output = ToolOutput {
                success: false,
                stdout: String::new(),
                // A proxy process can inherit stderr and outlive ssh.
                stderr: said
                    .recv_timeout(Duration::from_millis(250))
                    .unwrap_or_default(),
            };
            return Err(ssh::failure(&output, target));
        }
        thread::sleep(POLL);
    }
}

fn close_when_idle(link: &Arc<Link>, pid: u32) {
    let link = Arc::downgrade(link);
    thread::spawn(move || loop {
        thread::sleep(IDLE / 5);
        let Some(link) = link.upgrade() else { return };
        let busy = *lock(&link.calls) > 0;
        let mut open = lock(&link.open);
        match &*open {
            // A new connection comes with a thread of its own.
            Some(known) if known.child.id() != pid => return,
            Some(known) if busy || known.used.elapsed() < IDLE => {}
            _ => {
                *open = None;
                return;
            }
        }
    });
}
