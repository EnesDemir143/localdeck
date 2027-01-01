//! `localdeck mcp`: what an agent's application starts. It only carries bytes between its stdin and
//! stdout and the running app. stdout belongs to the protocol; anything else goes to stderr.

use super::socket_path;
use crate::models::Platform;
use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const APP_ID: &str = "com.ogunbaysal.localdeck";
/// How long answers may still arrive after the agent has closed stdin.
const LAST_ANSWERS: Duration = Duration::from_secs(10);

pub fn run() -> ExitCode {
    match carry() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

// On Linux io::copy can splice between a pipe and a Unix socket. A duplex client
// needs each short request and reply immediately, without waiting for EOF.
fn relay(mut input: impl Read, mut output: impl Write) -> io::Result<bool> {
    let mut buffer = [0; 8192];
    let mut sent = false;
    loop {
        match input.read(&mut buffer) {
            Ok(0) => return Ok(sent),
            Ok(n) => {
                output.write_all(&buffer[..n])?;
                output.flush()?;
                sent = true;
            }
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
}

fn carry() -> Result<(), String> {
    let unreachable = |err: io::Error| match err.kind() {
        ErrorKind::NotFound | ErrorKind::ConnectionRefused => {
            "LocalDeck isn't running, or agent access is off in its settings.".to_string()
        }
        _ => format!("Could not connect to LocalDeck: {err}"),
    };
    let data_dir = data_dir().ok_or("Could not find LocalDeck's data folder: HOME is not set.")?;
    let mut from_app = UnixStream::connect(socket_path(&data_dir)).map_err(unreachable)?;
    let mut to_app = from_app.try_clone().map_err(unreachable)?;

    let input_ended = Arc::new(AtomicBool::new(false));
    let ended = input_ended.clone();
    std::thread::spawn(move || {
        let _ = relay(io::stdin().lock(), &mut to_app);
        ended.store(true, Ordering::Relaxed);
        let _ = to_app.shutdown(Shutdown::Write);
        std::thread::sleep(LAST_ANSWERS);
        std::process::exit(0);
    });

    // An error here means that one of the two sides is gone, which is a normal end.
    let received = relay(&mut from_app, io::stdout().lock());
    if matches!(received, Ok(false)) && !input_ended.load(Ordering::Relaxed) {
        return Err("LocalDeck closed the connection: too many agents are connected, or agent access was just switched off.".into());
    }
    Ok(())
}

/// The folder Tauri gives the app, found without starting Tauri.
fn data_dir() -> Option<PathBuf> {
    let home = || std::env::home_dir().filter(|home| !home.as_os_str().is_empty());
    let base = match Platform::current() {
        Platform::Macos => home()?.join("Library/Application Support"),
        Platform::Linux | Platform::Other => std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .or_else(|| Some(home()?.join(".local/share")))?,
    };
    Some(base.join(APP_ID))
}

#[cfg(test)]
mod tests {
    /// Otherwise the bridge looks for the app in the wrong folder.
    #[test]
    fn the_bridge_and_tauri_agree_on_the_app_id() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], super::APP_ID);
    }
}
