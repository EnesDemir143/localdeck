//! Agent access: an MCP server on a Unix socket in LocalDeck's data folder, which only this user
//! can open. `localdeck mcp` ([`bridge`]) connects an agent's stdin and stdout to it.

pub mod bridge;
mod tools;
mod view;

use crate::models::AgentAccess;
use crate::services::runtime::{lock, Runtime};
use rmcp::transport::async_rw::AsyncRwTransport;
use rmcp::ServiceExt;
use std::fs::{self, DirBuilder, File, Permissions, TryLockError};
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{SocketAddr, UnixListener as StdListener};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::async_runtime::JoinHandle;
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinSet;
use tools::Tools;

const MAX_CONNECTIONS: usize = 32;
/// Requests are small; rmcp would buffer up to 16 MiB for each connection.
const MAX_REQUEST_BYTES: usize = 1024 * 1024;
/// Accepting fails for as long as there are no file descriptors left, for example.
const ACCEPT_RETRY: Duration = Duration::from_secs(1);

fn socket_path(data_dir: &Path) -> PathBuf {
    data_dir.join("mcp").join("mcp.sock")
}

/// The socket exists only while access is not `Off`. What a connected agent may do is decided at
/// every call, by the settings of that moment.
pub struct AgentServer {
    runtime: Arc<Runtime>,
    path: PathBuf,
    socket: Mutex<Socket>,
}

enum Socket {
    Closed,
    Open { _open: OpenSocket },
    Failed(String),
}

impl AgentServer {
    pub fn new(runtime: Arc<Runtime>, data_dir: &Path) -> Self {
        Self {
            runtime,
            path: socket_path(data_dir),
            socket: Mutex::new(Socket::Closed),
        }
    }

    /// Opens or closes the socket as the settings say. Tries again after a failure.
    pub fn sync(&self) {
        let mut socket = lock(&self.socket);
        let wanted = self.runtime.settings().agent_access != AgentAccess::Off;
        match (&*socket, wanted) {
            (_, false) => *socket = Socket::Closed,
            (Socket::Open { .. }, true) => {}
            (Socket::Closed | Socket::Failed(_), true) => {
                *socket = match OpenSocket::open(&self.path, &self.runtime) {
                    Ok(open) => Socket::Open { _open: open },
                    Err(reason) => {
                        tracing::warn!(%reason, "agents can't connect");
                        Socket::Failed(reason)
                    }
                };
            }
        }
    }

    /// Whether agents can connect, and why they can't although they should.
    pub fn status(&self) -> (bool, Option<String>) {
        match &*lock(&self.socket) {
            Socket::Closed => (false, None),
            Socket::Open { .. } => (true, None),
            Socket::Failed(reason) => (false, Some(reason.clone())),
        }
    }

    /// Ends every connection and removes the socket.
    pub fn close(&self) {
        *lock(&self.socket) = Socket::Closed;
    }
}

struct OpenSocket {
    path: PathBuf,
    /// Held while the socket is served, so that no other LocalDeck takes it for a dead one.
    lock: File,
    accepting: JoinHandle<()>,
}

impl OpenSocket {
    fn open(path: &Path, runtime: &Arc<Runtime>) -> Result<Self, String> {
        let shown = path.display();
        if SocketAddr::from_pathname(path).is_err() {
            return Err(format!(
                "The path of LocalDeck's data folder is too long for a socket: {shown}"
            ));
        }
        let failed = |err: io::Error| format!("Could not open the socket {shown}: {err}");
        let folder = path.parent().unwrap_or(path);
        private_folder(folder).map_err(failed)?;

        let lock = File::create(folder.join("mcp.lock")).map_err(failed)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(
                    "Another running LocalDeck already answers agents. Quit it, then switch agent access off and on again here."
                        .into(),
                )
            }
            Err(TryLockError::Error(err)) => return Err(failed(err)),
        }
        // Nobody holds the lock, so a socket that is still here was left by a crash.
        match fs::remove_file(path) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(failed(err)),
            _ => {}
        }
        let listener = listen(path).map_err(failed)?;
        Ok(Self {
            path: path.to_path_buf(),
            lock,
            accepting: tauri::async_runtime::spawn(accept(listener, runtime.clone())),
        })
    }
}

impl Drop for OpenSocket {
    fn drop(&mut self) {
        // The task owns the connections, so they end with it.
        self.accepting.abort();
        let _ = fs::remove_file(&self.path);
        // Closing the file is not enough while a process being started still has a copy of it.
        let _ = self.lock.unlock();
    }
}

/// Creates `folder` for this user only, or takes the rights of others away.
fn private_folder(folder: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    fs::set_permissions(folder, Permissions::from_mode(0o700))
}

fn listen(path: &Path) -> io::Result<UnixListener> {
    let listener = StdListener::bind(path)?;
    fs::set_permissions(path, Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    let handle = tauri::async_runtime::handle();
    let _context = handle.inner().enter();
    UnixListener::from_std(listener)
}

async fn accept(listener: UnixListener, runtime: Arc<Runtime>) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            Some(_) = connections.join_next() => {}
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) if connections.len() < MAX_CONNECTIONS => {
                    connections.spawn(serve(stream, Tools::new(runtime.clone())));
                }
                // Closed at once: a full queue would look like a dead socket.
                Ok(_) => tracing::warn!("too many agents are connected"),
                Err(err) => {
                    tracing::warn!(%err, "could not accept an agent");
                    tokio::time::sleep(ACCEPT_RETRY).await;
                }
            }
        }
    }
}

/// Ends when the agent leaves. Dropping it ends the connection.
async fn serve(stream: UnixStream, tools: Tools) {
    let (read, write) = stream.into_split();
    let transport = AsyncRwTransport::new(read, write).with_max_line_length(MAX_REQUEST_BYTES);
    match tools.serve(transport).await {
        Ok(running) => {
            let _ = running.waiting().await;
        }
        Err(err) => tracing::debug!(%err, "an agent left before it was connected"),
    }
}
