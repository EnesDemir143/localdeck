//! Stand-ins for targets other than macOS/Linux: same API, every action is unsupported.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Child;
use std::sync::LazyLock;

use super::Signal;
use crate::error::{AppError, AppResult};
use crate::models::{EditorInfo, PrimaryCommand};

fn unsupported<T>() -> AppResult<T> {
    Err(AppError::Unsupported(
        "LocalDeck supports macOS and Linux only".to_string(),
    ))
}

pub fn send_signal(_pid: u32, _signal: Signal) -> AppResult<()> {
    unsupported()
}

pub fn open_url(_url: &str) -> AppResult<()> {
    unsupported()
}

pub fn open_folder(_path: &Path) -> AppResult<()> {
    unsupported()
}

pub fn detect_editors() -> Vec<EditorInfo> {
    Vec::new()
}

pub fn default_editor_id() -> Option<String> {
    None
}

pub fn open_in_editor(_editor_id: &str, _path: &Path) -> AppResult<()> {
    unsupported()
}

pub fn detect_terminals() -> Vec<crate::models::TerminalInfo> {
    Vec::new()
}

pub fn open_terminal(_path: &Path, _terminal_id: Option<&str>) -> AppResult<()> {
    unsupported()
}

pub fn spawn_managed(
    _command: &PrimaryCommand,
    _env: &[(String, String)],
    _output: Option<&std::fs::File>,
) -> AppResult<Child> {
    unsupported()
}

pub fn open_log(_path: &Path, _anew: bool) -> std::io::Result<std::fs::File> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// The process `PATH`; there is no login shell to ask on these targets.
pub fn user_path() -> &'static OsStr {
    static PATH: LazyLock<std::ffi::OsString> =
        LazyLock::new(|| std::env::var_os("PATH").unwrap_or_default());
    PATH.as_os_str()
}

pub fn find_program(_name: &str) -> Option<std::path::PathBuf> {
    None
}

pub fn spawn_tool(
    _program: &Path,
    _args: &[std::ffi::OsString],
    _env: &[(&str, &str)],
) -> AppResult<Child> {
    unsupported()
}

pub fn signal_tool(_child_pid: u32, _signal: Signal) {}

pub fn await_exit(_child: &Child) {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub fn tool_output(
    _program: &Path,
    _args: &[std::ffi::OsString],
    _env: &[(&str, &str)],
    _timeout: std::time::Duration,
) -> AppResult<ToolOutput> {
    unsupported()
}
