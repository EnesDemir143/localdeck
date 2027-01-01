//! Signing `cloudflared` and `tailscale` in through the user's browser.
//!
//! Each tool does it itself and waits for the user. What it prints may contain an address that
//! belongs to this sign-in alone, so its output is neither kept nor logged.

use super::log::read_lines;
use super::outside::Outside;
use super::supervisor::{State, Tunnels};
use super::types::{ToolCommand, ToolPaths};
use super::{cloudflared, program, tailscale};
use crate::error::{AppError, AppResult};
use crate::models::{SignIn, ToolState, TunnelTool, TunnelToolId};
use crate::platform::{self, Signal};
use crate::services::runtime::{lock, Runtime};
use std::collections::HashMap;
use std::io::{BufReader, Read};
use std::process::Child;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How long a tool that has ended may keep its output open before the rest is given up.
const LAST_WORDS: Duration = Duration::from_millis(500);
const QUIT_GRACE: Duration = Duration::from_secs(1);
const CLOUDFLARE_PAGE: &str = "https://dash.cloudflare.com/argotunnel";
const TAILSCALE_PAGE: &str = "https://login.tailscale.com/";

enum Event {
    Line(String),
    /// One of the two outputs is at its end.
    Closed,
    Ended,
    Stop,
}

/// The sign-ins that wait for the user.
#[derive(Default)]
pub struct SignIns {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Default)]
struct Waiting {
    quitting: bool,
    tools: HashMap<TunnelToolId, Sender<Event>>,
}

impl SignIns {
    fn stop(&self, tool: TunnelToolId) {
        if let Some(events) = lock(&self.waiting).tools.get(&tool) {
            let _ = events.send(Event::Stop);
        }
    }

    /// Ends all of them and refuses new ones. Returns at once.
    pub fn quit(&self) {
        let mut waiting = lock(&self.waiting);
        waiting.quitting = true;
        for events in waiting.tools.values() {
            let _ = events.send(Event::Stop);
        }
    }

    /// Returns once none is left, or after [`QUIT_GRACE`].
    pub fn await_end(&self) {
        let waiting = lock(&self.waiting);
        let _ = self
            .changed
            .wait_timeout_while(waiting, QUIT_GRACE, |waiting| !waiting.tools.is_empty());
    }
}

/// What a tool has said so far.
struct Talk<'a> {
    tool: TunnelToolId,
    outside: &'a Outside,
    /// The address for the user comes next.
    wants_browser: bool,
    opened: bool,
}

/// How waiting for a tool ended.
#[derive(Debug, PartialEq, Eq)]
enum End {
    /// The tool ended, or has nothing more to do. A lookup tells whether it worked.
    Done,
    /// It did not work, for this reason.
    Failed(String),
    Stopped,
}

impl Talk<'_> {
    fn hear(&mut self, line: &str) -> Option<End> {
        let line = line.trim();
        match self.tool {
            TunnelToolId::Cloudflared => {
                // It opens the browser itself, and asks for this only when that failed.
                self.wants_browser |= line.starts_with("Please open the following URL");
                if !self.wants_browser || !line.starts_with(CLOUDFLARE_PAGE) {
                    return None;
                }
            }
            TunnelToolId::Tailscale => {
                if line.contains("ccess denied") {
                    return Some(End::Failed(
                        "Your user account may not change Tailscale. Its administrator can allow that with `sudo tailscale set --operator=$USER`."
                            .to_string(),
                    ));
                }
                // The user has signed in; the rest is up to an admin of the tailnet.
                if line.starts_with("To approve your machine") {
                    return Some(End::Done);
                }
                self.wants_browser |= line.starts_with("To authenticate, visit");
                if !self.wants_browser || !line.contains("://") {
                    return None;
                }
                if !line.starts_with(TAILSCALE_PAGE) {
                    return Some(End::Failed(
                        "Your tailnet has a login page of its own. Run `tailscale up` in a terminal to sign in."
                            .to_string(),
                    ));
                }
            }
        }
        if std::mem::replace(&mut self.opened, true) || (self.outside.open_url)(line).is_ok() {
            return None;
        }
        let command = match self.tool {
            TunnelToolId::Cloudflared => "cloudflared tunnel login",
            TunnelToolId::Tailscale => "tailscale up",
        };
        Some(End::Failed(format!(
            "The browser could not be opened. Run `{command}` in a terminal to sign in."
        )))
    }

    /// Follows the tool until it has ended or need not go on.
    fn follow(&mut self, events: &Receiver<Event>) -> End {
        let mut deadline = Instant::now() + self.outside.sign_in_within;
        let (mut ended, mut open) = (false, 2);
        while !ended || open > 0 {
            match events.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Event::Line(line)) => {
                    if let Some(end) = self.hear(&line) {
                        return end;
                    }
                }
                Ok(Event::Closed) => open -= 1,
                Ok(Event::Ended) => {
                    ended = true;
                    deadline = Instant::now() + LAST_WORDS;
                }
                Ok(Event::Stop) => return End::Stopped,
                Err(RecvTimeoutError::Timeout) if !ended => {
                    return End::Failed("Nobody signed in in time. Try again.".to_string())
                }
                Err(_) => break,
            }
        }
        End::Done
    }
}

fn read_to_events(pipe: Option<impl Read + Send + 'static>, events: Sender<Event>) {
    thread::spawn(move || {
        if let Some(pipe) = pipe {
            let _ = read_lines(BufReader::new(pipe), |line| {
                let _ = events.send(Event::Line(line.to_string()));
            });
        }
        let _ = events.send(Event::Closed);
    });
}

fn tool_mut(state: &mut State, tool: TunnelToolId) -> &mut TunnelTool {
    match tool {
        TunnelToolId::Cloudflared => &mut state.cloudflared.tool,
        TunnelToolId::Tailscale => &mut state.tailscale.tool,
    }
}

impl Tunnels {
    fn sign_in(
        self: &Arc<Self>,
        tool: TunnelToolId,
        command: &ToolCommand,
        paths: ToolPaths,
    ) -> AppResult<()> {
        let (events, inbox) = channel();
        let mut waiting = lock(&self.sign_ins.waiting);
        if waiting.quitting {
            return Err(AppError::Unsupported("LocalDeck is quitting".to_string()));
        }
        if waiting.tools.contains_key(&tool) {
            return Ok(());
        }
        let mut child = platform::spawn_tool(&command.program, &command.args, &command.env)?;
        waiting.tools.insert(tool, events.clone());
        drop(waiting);
        read_to_events(child.stdout.take(), events.clone());
        read_to_events(child.stderr.take(), events.clone());
        self.show_sign_in(tool, SignIn::Waiting, None);

        let tunnels = self.clone();
        thread::spawn(move || tunnels.await_sign_in(tool, child, events, &inbox, &paths));
        Ok(())
    }

    fn show_sign_in(&self, tool: TunnelToolId, sign_in: SignIn, error: Option<String>) {
        let mut state = lock(&self.state);
        let shown = tool_mut(&mut state, tool);
        shown.sign_in = sign_in;
        shown.sign_in_error = error;
        drop(state);
        self.scans.request();
    }

    fn await_sign_in(
        &self,
        tool: TunnelToolId,
        mut child: Child,
        events: Sender<Event>,
        inbox: &Receiver<Event>,
        paths: &ToolPaths,
    ) {
        let outside = lock(&self.outside).clone();
        let mut talk = Talk {
            tool,
            outside: &outside,
            wants_browser: false,
            opened: false,
        };
        let end = thread::scope(|scope| {
            let child = &child;
            scope.spawn(move || {
                platform::await_exit(child);
                let _ = events.send(Event::Ended);
            });
            let end = talk.follow(inbox);
            // Not collected yet, so the number is still its own.
            match tool {
                // On Linux the browser it opened may be in its process group.
                TunnelToolId::Cloudflared => {
                    let _ = platform::send_signal(child.id(), Signal::Kill);
                }
                // Often a script around the real program.
                TunnelToolId::Tailscale => platform::signal_tool(child.id(), Signal::Kill),
            }
            end
        });
        let succeeded = child.wait().is_ok_and(|status| status.success());
        let error = match end {
            End::Failed(reason) => Some(reason),
            End::Done if !succeeded => Some("The sign-in was not finished. Try again.".to_string()),
            End::Done | End::Stopped => None,
        };
        // The lookup below corrects this, and drops the error if it worked after all.
        self.show_sign_in(tool, SignIn::Possible, error);
        let mut waiting = lock(&self.sign_ins.waiting);
        waiting.tools.remove(&tool);
        let quitting = waiting.quitting;
        drop(waiting);
        self.sign_ins.changed.notify_all();
        if quitting {
            return;
        }
        // One that began earlier could bring back what was true before.
        let _turn = self.lookups.turn();
        match tool {
            TunnelToolId::Cloudflared => self.look_at_cloudflared(paths, false),
            TunnelToolId::Tailscale => {
                self.look_at_tailscale(paths);
            }
        }
    }
}

impl Runtime {
    /// Opens the tool's own login page. `TunnelTool::sign_in` says how it goes.
    pub fn sign_in_tool(&self, tool: TunnelToolId) -> AppResult<()> {
        let (command, paths) = match tool {
            TunnelToolId::Cloudflared => {
                let (known, paths) = self.cloudflared();
                let program = program(&known, paths.cloudflared.clone(), "cloudflared")?;
                let dir = paths.cloudflared_dir.as_deref();
                if dir.and_then(cloudflared::certificate).is_some() {
                    self.tunnels.look(false);
                    return Ok(());
                }
                (cloudflared::login_command(&program), paths)
            }
            TunnelToolId::Tailscale => {
                let paths = self.tunnels.tool_paths();
                let found = self.tunnels.look_at_tailscale(&paths).tool;
                if found.state == ToolState::Ready {
                    return Ok(());
                }
                match paths.tailscale.as_deref() {
                    Some(program) if found.sign_in == SignIn::Possible => {
                        (tailscale::up_command(program), paths)
                    }
                    _ => {
                        let message = found.message.unwrap_or_default();
                        return Err(AppError::ToolUnavailable(message));
                    }
                }
            }
        };
        self.tunnels.sign_in(tool, &command, paths)
    }

    /// Ends the tool that waits for the user. One that doesn't wait is fine.
    pub fn cancel_sign_in(&self, tool: TunnelToolId) -> AppResult<()> {
        self.tunnels.sign_ins.stop(tool);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a tool's output leads to, and the addresses that were opened.
    fn talk(tool: TunnelToolId, output: &str, can_open: bool) -> (Option<End>, Vec<String>) {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let seen = opened.clone();
        let outside = Outside {
            open_url: Box::new(move |url| {
                lock(&seen).push(url.to_string());
                let refused = || AppError::OpenFailed("no browser".into());
                can_open.then_some(()).ok_or_else(refused)
            }),
            ..Outside::default()
        };
        let mut talk = Talk {
            tool,
            outside: &outside,
            wants_browser: false,
            opened: false,
        };
        let end = output.lines().find_map(|line| talk.hear(line));
        let opened = lock(&opened).clone();
        (end, opened)
    }

    const PAGE: &str = "https://dash.cloudflare.com/argotunnel?aud=&callback=https%3A%2F%2Flogin.cloudflareaccess.org%2Fkey%3D";

    #[test]
    fn the_cloudflare_page_is_opened_only_when_cloudflared_could_not() {
        let did = format!("A browser window should have opened at the following URL:\n\n{PAGE}\n\nIf the browser failed to open, please visit the URL above directly in your browser.\n");
        let cloudflared =
            |output: &str, can_open| talk(TunnelToolId::Cloudflared, output, can_open);
        assert_eq!(cloudflared(&did, true), (None, vec![]));

        let failed = format!("Please open the following URL and log in with your Cloudflare account:\n\n{PAGE}\n\nLeave cloudflared running to download the cert automatically.\n");
        assert_eq!(cloudflared(&failed, true), (None, vec![PAGE.to_string()]));
        let (end, _) = cloudflared(&failed, false);
        let Some(End::Failed(reason)) = end else {
            panic!("{end:?}");
        };
        assert!(reason.contains("cloudflared tunnel login"));
        assert!(!reason.contains("callback"), "the address stays secret");
    }

    #[test]
    fn only_tailscales_own_login_page_is_opened() {
        let tailscale = |output: &str| talk(TunnelToolId::Tailscale, output, true);
        let page = "https://login.tailscale.com/a/0123456789abcdef";
        let visit = |url: &str| format!("\nTo authenticate, visit:\n\n\t{url}\n\n");
        let twice = visit(page) + &visit("https://login.tailscale.com/a/other");
        assert_eq!(tailscale(&twice), (None, vec![page.to_string()]));

        for other in [
            "https://headscale.example.com/register/x",
            "https://login.tailscale.com.example.com/a/x",
        ] {
            let (end, opened) = tailscale(&visit(other));
            assert!(matches!(end, Some(End::Failed(_))), "{other}: {end:?}");
            assert!(opened.is_empty(), "{other}");
        }

        let approve =
            "To approve your machine, visit (as admin):\n\n\thttps://login.tailscale.com/admin\n";
        assert_eq!(tailscale(approve), (Some(End::Done), vec![]));
        let (end, _) = tailscale("Access denied: prefs write access denied\n");
        assert!(matches!(end, Some(End::Failed(reason)) if reason.contains("--operator")));
    }
}
