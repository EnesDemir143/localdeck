//! Tunnels: shares of a local port and existing named tunnels.
//! See `docs/superpowers/specs/2027-01-01-tunnels-design.md`.
//!
//! `supervisor` owns the state and the child processes, `run` is one of LocalDeck's own tunnels,
//! `discovery` finds everyone else's, `overview` merges them for the snapshot. The two tools are
//! `cloudflared` and `tailscale`: arguments in, [`types`] out. `domain` is for addresses on the
//! user's own domain, `sign_in` for both tools' login pages, `outside` the browser and the internet.
//! This file is what the other commands call.

pub mod cloudflared;
mod discovery;
mod domain;
pub(super) mod log;
pub mod outside;
mod overview;
pub(super) mod qr;
pub(super) mod run;
pub mod service;
mod sign_in;
mod supervisor;
pub mod tailscale;
pub mod types;

pub use supervisor::Tunnels;

use crate::error::{AppError, AppResult};
use crate::models::{
    PortInfo, ShareRequest, ToolState, TunnelLogLine, TunnelProvider, TunnelStatus, TunnelTool,
};
use crate::platform::{self, Signal};
use crate::services::process_service::signal_checked;
use crate::services::runtime::{lock, unix_ms, Runtime};
use overview::{process_id, serve_id};
use run::Run;
use std::path::PathBuf;
use std::time::Duration;
use types::{ToolCommand, ToolPaths};

const SWITCH_OFF_TIMEOUT: Duration = Duration::from_secs(10);
/// The only place a tailnet owner is sent to allow Serve or Funnel.
const SETUP_ORIGIN: &str = "https://login.tailscale.com/";

fn not_found(id: &str) -> AppError {
    AppError::TunnelNotFound { id: id.to_string() }
}

fn program(tool: &TunnelTool, path: Option<PathBuf>, name: &str) -> AppResult<PathBuf> {
    path.filter(|_| tool.state == ToolState::Ready)
        .ok_or_else(|| {
            let message = tool.message.clone();
            AppError::ToolUnavailable(
                message.unwrap_or_else(|| format!("`{name}` can't be used on this machine")),
            )
        })
}

/// Where a port is served, if it answers web requests.
fn origin_of(port: &PortInfo) -> AppResult<&str> {
    let origin = port.url.as_deref().and_then(service::origin);
    origin.ok_or_else(|| {
        AppError::InvalidInput(format!("Port {} doesn't answer web requests", port.port))
    })
}

impl Runtime {
    /// Use these tools instead of looking for the user's (tests).
    pub fn set_tool_paths(&self, paths: ToolPaths) {
        lock(&self.tunnels.state).paths = Some(paths);
    }

    /// Returns the new tunnel's id.
    pub fn share_port(&self, request: ShareRequest) -> AppResult<String> {
        let snapshot = self.snapshot();
        let port = snapshot.ports.iter().find(|p| p.id == request.port_id);
        let port = port.ok_or_else(|| AppError::PortNotFound {
            id: request.port_id.clone(),
        })?;
        let origin = origin_of(port)?;
        match request.provider {
            TunnelProvider::CloudflareQuick => self.share_with_cloudflare(port, origin, &request),
            TunnelProvider::CloudflareNamed | TunnelProvider::SshForward => {
                Err(AppError::InvalidInput(
                    "A port of this machine can't be shared this way".to_string(),
                ))
            }
            TunnelProvider::TailscaleServe | TunnelProvider::TailscaleFunnel => {
                // Ignoring them would show the page to more people than intended.
                if !request.allowed_emails.is_empty() {
                    return Err(AppError::InvalidInput(
                        "Only a Quick Tunnel can be limited to invited emails".to_string(),
                    ));
                }
                let funnel = request.provider == TunnelProvider::TailscaleFunnel;
                self.share_with_tailscale(port, origin, funnel)
            }
        }
    }

    fn share_with_cloudflare(
        &self,
        port: &PortInfo,
        origin: &str,
        request: &ShareRequest,
    ) -> AppResult<String> {
        let emails = cloudflared::clean_emails(&request.allowed_emails)?;
        let (tool, paths) = self.cloudflared();
        let program = program(&tool, paths.cloudflared, "cloudflared")?;
        if !emails.is_empty() && !cloudflared::supports_invites(tool.version.as_deref()) {
            return Err(AppError::ToolUnavailable(
                "Inviting emails needs a newer version of `cloudflared`".to_string(),
            ));
        }
        let command =
            cloudflared::quick_command(&program, origin, &emails, request.local_host_header);
        self.start_share(port, origin, TunnelProvider::CloudflareQuick, |run, _| {
            run.allowed_emails = emails;
            Ok(command)
        })
    }

    fn share_with_tailscale(
        &self,
        port: &PortInfo,
        origin: &str,
        funnel: bool,
    ) -> AppResult<String> {
        let paths = self.tunnels.tool_paths();
        let facts = self.tunnels.look_at_tailscale(&paths);
        let program = program(&facts.tool, paths.tailscale, "tailscale")?;
        let provider = if funnel {
            TunnelProvider::TailscaleFunnel
        } else {
            TunnelProvider::TailscaleServe
        };
        self.start_share(port, origin, provider, |run, own_ports| {
            let used = [&facts.used_ports[..], own_ports].concat();
            let https_port = tailscale::free_https_port(&used, funnel).ok_or_else(|| {
                AppError::InvalidInput(
                    "Tailscale already uses every port this could be shared on".to_string(),
                )
            })?;
            run.https_port = Some(https_port);
            Ok(tailscale::share_command(
                &program, origin, https_port, funnel,
            ))
        })
    }

    /// Lists the share, then starts its tool. `prepare` gets the HTTPS ports of the other shares;
    /// nothing else can take one before the new share is listed.
    fn start_share(
        &self,
        port: &PortInfo,
        origin: &str,
        provider: TunnelProvider,
        prepare: impl FnOnce(&mut Run, &[u16]) -> AppResult<ToolCommand>,
    ) -> AppResult<String> {
        let mut state = lock(&self.tunnels.state);
        let same = |run: &Run| run.is_share_of(None, provider, port.port);
        if state.runs.iter().any(|run| same(run) && !run.has_failed()) {
            return Err(AppError::InvalidInput(format!(
                "Port {} is already shared this way",
                port.port
            )));
        }
        let serial = state.next_serial();
        let id = format!("share:{serial}");
        let mut run = Run::new(serial, id.clone(), provider, unix_ms());
        run.origin = Some(origin.to_string());
        run.local_port = Some(port.port);
        let command = prepare(&mut run, &state.https_ports())?;
        // Trying again replaces the failed attempt.
        state.runs.retain(|run| !same(run));
        state.add(run)?;
        drop(state);
        self.tunnels.start(serial, &command)?;
        Ok(id)
    }

    /// What is known about `cloudflared`; looks for it first if nobody has yet.
    fn cloudflared(&self) -> (TunnelTool, ToolPaths) {
        let tool = || lock(&self.tunnels.state).cloudflared.tool.clone();
        let mut known = tool();
        if known.state == ToolState::Unknown {
            self.tunnels.look(false);
            known = tool();
        }
        (known, self.tunnels.tool_paths())
    }

    pub fn run_named_tunnel(&self, id: &str, even_if_elsewhere: bool) -> AppResult<()> {
        let (tool, paths) = self.cloudflared();
        let domains = lock(&self.db).list_domain_shares()?;
        let mut state = lock(&self.tunnels.state);
        let named = state.startable(id)?;
        let program = program(&tool, paths.cloudflared, "cloudflared")?;
        if named.edge_connections > 0 && !even_if_elsewhere {
            return Err(AppError::InvalidInput(
                "This tunnel already runs on another machine".to_string(),
            ));
        }
        if let Some(domain) = domains.iter().find(|domain| domain.tunnel_id == named.id) {
            drop(state);
            return self.run_domain(domain);
        }
        let command = cloudflared::named_command(&program, &named.id, named.in_local_config);
        let name = named.name.clone();
        let serial = state.next_serial();
        let provider = TunnelProvider::CloudflareNamed;
        let mut run = Run::new(serial, id.to_string(), provider, unix_ms());
        run.name = Some(name);
        // Only a failed one can be left.
        state.runs.retain(|run| run.id != id);
        state.add(run)?;
        drop(state);
        self.tunnels.start(serial, &command)
    }

    /// Stops a tunnel; a failed one is taken off the list.
    pub fn stop_tunnel(&self, id: &str) -> AppResult<()> {
        let mut state = lock(&self.tunnels.state);
        if let Some(index) = state.runs.iter().position(|run| run.id == id) {
            match state.runs[index].status() {
                TunnelStatus::Failed => {
                    state.runs.remove(index);
                }
                TunnelStatus::Stopping => {}
                _ => self.tunnels.end(&mut state.runs[index]),
            }
            drop(state);
            self.request_scan();
            return Ok(());
        }
        let named = &state.cloudflared.named;
        let strangers = state.strangers.iter().map(|stranger| &stranger.process);
        let processes: Vec<_> = strangers
            .filter(|process| process_id(process, named) == id)
            .map(|process| (process.pid, process.started_at))
            .collect();
        let known = state.overview().tunnels.iter().any(|t| t.id == id);
        drop(state);
        if !processes.is_empty() {
            let result = end_processes(&processes);
            self.request_scan();
            return result;
        }
        match id.starts_with("tailscale:") {
            _ if !known => Err(not_found(id)),
            true => self.switch_off(id),
            false => Err(AppError::InvalidInput(
                "This tunnel isn't running".to_string(),
            )),
        }
    }

    /// Takes one entry out of the Serve configuration.
    fn switch_off(&self, id: &str) -> AppResult<()> {
        // A lookup at the same time could bring the entry back.
        let _turn = self.tunnels.lookups.turn();
        let paths = self.tunnels.tool_paths();
        let (tool, entry) = {
            let state = lock(&self.tunnels.state);
            let mut entries = state.tailscale.entries.iter();
            let entry = entries.find(|entry| serve_id(entry) == id).cloned();
            (state.tailscale.tool.clone(), entry)
        };
        let entry = entry.ok_or_else(|| not_found(id))?;
        if entry.foreground {
            return Err(AppError::InvalidInput(
                "This ends with the `tailscale` command that started it".to_string(),
            ));
        }
        let program = program(&tool, paths.tailscale.clone(), "tailscale")?;
        let command = tailscale::off_command(&program, &entry);
        let output = platform::tool_output(
            &command.program,
            &command.args,
            &command.env,
            SWITCH_OFF_TIMEOUT,
        );
        self.tunnels.look_at_tailscale(&paths);
        let output = output?;
        if output.success {
            return Ok(());
        }
        let reason = output.stderr.lines().find(|line| !line.trim().is_empty());
        Err(AppError::ToolUnavailable(
            reason
                .unwrap_or("Tailscale could not switch this off")
                .trim()
                .to_string(),
        ))
    }

    /// Looks for the tools and for tunnels started elsewhere; with `account` also asks Cloudflare.
    pub fn refresh_tunnels(&self, account: bool) -> AppResult<()> {
        let loaded = self.load_domains();
        self.tunnels.look(account);
        loaded
    }

    pub fn tunnel_log(&self, id: &str) -> AppResult<Vec<TunnelLogLine>> {
        let state = lock(&self.tunnels.state);
        if let Some(run) = state.runs.iter().find(|run| run.id == id) {
            return Ok(run.log.lines());
        }
        // LocalDeck only has the output of what it started.
        let known = state.overview().tunnels.iter().any(|t| t.id == id);
        known.then(Vec::new).ok_or_else(|| not_found(id))
    }

    pub fn open_tunnel_url(&self, id: &str, route: usize) -> AppResult<()> {
        platform::open_url(&self.tunnel_url(id, route)?)
    }

    pub fn open_tunnel_setup(&self, id: &str) -> AppResult<()> {
        let state = lock(&self.tunnels.state);
        let run = state.runs.iter().find(|run| run.id == id);
        let url = run.ok_or_else(|| not_found(id))?.setup_url.clone();
        drop(state);
        let url = url
            .filter(|url| url.starts_with(SETUP_ORIGIN))
            .ok_or_else(|| {
                AppError::InvalidInput("There is nothing to allow for this tunnel".to_string())
            })?;
        platform::open_url(&url)
    }

    /// The address as a QR code: an SVG `data:` URL.
    pub fn tunnel_qr(&self, id: &str, route: usize) -> AppResult<String> {
        qr::data_url(&self.tunnel_url(id, route)?)
    }

    fn tunnel_url(&self, id: &str, route: usize) -> AppResult<String> {
        let tunnels = lock(&self.tunnels.state).overview().tunnels;
        let tunnel = tunnels.into_iter().find(|tunnel| tunnel.id == id);
        // One that is set up on a remote is only known from looking there.
        let tunnel = tunnel.or_else(|| self.tunnel_seen_on_remote(id));
        let routes = tunnel.ok_or_else(|| not_found(id))?.routes;
        let route = routes.get(route).ok_or_else(|| {
            AppError::InvalidInput("This tunnel doesn't have this address any more".to_string())
        })?;
        Ok(route.url.clone())
    }

    /// LocalDeck is quitting: end every share it started, and every sign-in that waits. Blocks for
    /// about two seconds at most.
    pub fn end_tunnels(&self) {
        self.tunnels.sign_ins.quit();
        self.tunnels.end_all();
        self.tunnels.sign_ins.await_end();
    }
}

/// Asks processes LocalDeck didn't start to end. One that has already ended is fine.
fn end_processes(processes: &[(u32, Option<i64>)]) -> AppResult<()> {
    let results = processes
        .iter()
        .map(|(pid, started_at)| signal_checked(*pid, *started_at, Signal::Terminate));
    // All of them first: a tunnel may have several processes.
    let failures: Vec<AppError> = results.filter_map(Result::err).collect();
    failures
        .into_iter()
        .find(|err| !matches!(err, AppError::ProcessNotFound { .. }))
        .map_or(Ok(()), Err)
}
