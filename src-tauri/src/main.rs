// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    // Before logging and Tauri start: in this mode stdout belongs to the protocol.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "mcp") {
        return localdeck_lib::mcp::bridge::run();
    }
    localdeck_lib::run();
    ExitCode::SUCCESS
}
