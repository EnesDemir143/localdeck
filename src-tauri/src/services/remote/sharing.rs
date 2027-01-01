//! The tools for sharing on a remote, and the named tunnels that are set up there. The answers are
//! those of the same tools on this machine, so its parsers read them.

use super::capabilities::Account;
use super::probe::{clean, is_server_name, Facts, Place};
use super::script::Sections;
use crate::engine::raw::RawProcess;
use crate::models::{
    AccessLevel, RemoteId, ToolState, Tunnel, TunnelProvider, TunnelReach, TunnelRoute,
    TunnelStatus, TunnelTool,
};
use crate::platform::ToolOutput;
use crate::services::tunnels::types::CloudflaredKind;
use crate::services::tunnels::{cloudflared, service, tailscale};
use std::path::Path;

fn missing(message: &str) -> TunnelTool {
    TunnelTool {
        state: ToolState::Missing,
        message: Some(message.to_string()),
        ..TunnelTool::default()
    }
}

/// `tailscale`, which is only ready where the account may change Serve and `serve_was_read`: an
/// address that isn't seen must not count as gone.
pub fn tailscale_tool(sections: &Sections, account: &Account, serve_was_read: bool) -> TunnelTool {
    if !sections.has("tailscale") {
        return missing("Tailscale isn't installed on this server.");
    }
    let said = sections.lines("tailscale");
    let success = sections.first("tailscale-exit") == Some("0");
    // A client and a daemon of different versions put a warning first.
    let json = said.iter().position(|line| line.starts_with('{'));
    let mut tool = tailscale::tool(Ok(ToolOutput {
        success,
        stdout: said[json.unwrap_or(0)..].join("\n"),
        stderr: if success {
            String::new()
        } else {
            said.join("\n")
        },
    }));
    tool.version = tool.version.as_deref().map(clean);
    tool.message = tool.message.as_deref().map(clean);
    if tool.state != ToolState::Ready {
        tool.fix_command = tool.fix_command.map(|command| account.as_root(&command));
        return tool;
    }
    if !serve_was_read {
        tool.state = ToolState::NotReady;
        tool.message = Some("The settings of Tailscale Serve couldn't be read.".into());
        return tool;
    }
    // `"OperatorUser": "dev",`, and no line without one.
    let operator = sections.first("operator").unwrap_or_default();
    let operator = operator.split('"').nth(3);
    // Settings that couldn't be read prove nothing; Tailscale itself refuses then.
    let refused = sections.has("operator") && operator != Some(account.name.as_str());
    if refused && !account.is_root() {
        tool.state = ToolState::NotReady;
        tool.message = Some("This account may not change Tailscale Serve.".into());
        tool.fix_command =
            Some(account.as_root(&format!("tailscale set --operator={}", account.name)));
    }
    tool
}

pub fn cloudflared_tool(sections: &Sections) -> TunnelTool {
    if !sections.has("cloudflared") {
        return missing("cloudflared isn't installed on this server.");
    }
    let mut lines = sections.lines("cloudflared").iter();
    match lines.find_map(|line| cloudflared::version(line)) {
        Some(version) => TunnelTool {
            state: ToolState::Ready,
            version: Some(clean(&version)),
            ..TunnelTool::default()
        },
        None => TunnelTool {
            state: ToolState::NotReady,
            message: Some("cloudflared is installed but does not run.".into()),
            ..TunnelTool::default()
        },
    }
}

/// A tunnel whose credentials or config are on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// UUID.
    pub id: String,
    pub name: String,
    pub routes: Vec<TunnelRoute>,
    pub has_credentials: bool,
    /// The config file that is about it.
    config: Option<String>,
}

/// A running `cloudflared tunnel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pid: u32,
    /// By a LocalDeck, which shows it itself.
    own: bool,
    kind: CloudflaredKind,
    config: Option<String>,
}

const MAX_TUNNELS: usize = 200;

pub fn named(sections: &Sections) -> Vec<Named> {
    let id_of = |path: &Path| cloudflared::uuid(path.file_stem()?.to_str()?);
    let unnamed = |id: String| Named {
        name: id.clone(),
        id,
        routes: Vec::new(),
        has_credentials: false,
        config: None,
    };
    let mut tunnels: Vec<Named> = Vec::new();
    for path in sections.lines("tunnel-credentials") {
        let Some(id) = id_of(Path::new(path)) else {
            continue;
        };
        if !tunnels.iter().any(|tunnel| tunnel.id == id) {
            tunnels.push(Named {
                has_credentials: true,
                ..unnamed(id)
            });
        }
    }

    // Each begins with a line `file <path>`.
    let lines = sections.lines("tunnel-configs");
    let starts = (0..lines.len()).filter(|at| lines[*at].starts_with("file "));
    for start in starts {
        let body = lines[start + 1..]
            .iter()
            .take_while(|line| !line.starts_with("file "));
        let mut readable = false;
        let mut text = String::new();
        for line in body {
            match line.strip_prefix("line ") {
                Some(line) => text.extend([line, "\n"]),
                None => readable |= line == "readable",
            }
        }
        let config = cloudflared::parse_config(&text);
        let reference = config.tunnel.as_deref().unwrap_or_default();
        let credentials = config.credentials_file.as_deref();
        let id = cloudflared::uuid(reference).or_else(|| credentials.and_then(id_of));
        let Some(id) = id else {
            continue;
        };
        let at = tunnels.iter().position(|tunnel| tunnel.id == id);
        let at = at.unwrap_or_else(|| {
            tunnels.push(unnamed(id.clone()));
            tunnels.len() - 1
        });
        let tunnel = &mut tunnels[at];
        // The first one is what cloudflared would take.
        if tunnel.config.is_some() {
            continue;
        }
        if !reference.is_empty() && !reference.eq_ignore_ascii_case(&id) {
            tunnel.name = clean(reference);
        }
        if credentials.is_some() {
            tunnel.has_credentials = readable;
        }
        tunnel.routes = config.routes.into_iter().filter_map(route).collect();
        tunnel.config = Some(lines[start]["file ".len()..].to_string());
    }
    tunnels.truncate(MAX_TUNNELS);
    tunnels
}

/// What the server calls an address must be one on the internet before anyone opens it.
fn route(route: TunnelRoute) -> Option<TunnelRoute> {
    let host = route.url.strip_prefix("https://")?.split('/').next()?;
    (is_server_name(host) && host.contains('.')).then(|| TunnelRoute {
        service: clean(&route.service),
        ..route
    })
}

pub fn runs(sections: &Sections) -> Vec<Run> {
    let lines = sections.lines("tunnel-processes");
    let starts = (0..lines.len()).filter(|at| lines[*at].starts_with("pid "));
    starts
        .filter_map(|start| {
            let pid = lines[start]["pid ".len()..].parse().ok()?;
            let body = || {
                let rest = lines[start + 1..].iter();
                rest.take_while(|line| !line.starts_with("pid "))
            };
            let mut args = body().filter_map(|line| line.strip_prefix("argument "));
            let mut kept: Vec<String> = Vec::new();
            let mut config = None;
            while let Some(arg) = args.next() {
                // Taken out: the parser would look for this file on this machine.
                match arg.trim_start_matches('-').split_once('=') {
                    Some(("config", path)) if arg.starts_with('-') => config = Some(path),
                    _ if matches!(arg, "--config" | "-config") => config = args.next(),
                    _ => kept.push(arg.to_string()),
                }
            }
            let process = RawProcess {
                pid,
                parent_pid: None,
                name: "cloudflared".into(),
                executable: None,
                args: kept,
                cwd: None,
                cpu_usage: 0.0,
                memory_bytes: 0,
                started_at: None,
                access: AccessLevel::Full,
            };
            Some(Run {
                pid,
                own: body().any(|line| line == "own"),
                kind: cloudflared::running(&[process]).pop()?.kind,
                config: config.map(str::to_string),
            })
        })
        .take(MAX_TUNNELS)
        .collect()
}

impl Run {
    fn is_of(&self, tunnel: &Named) -> bool {
        match (&self.kind, &self.config) {
            (CloudflaredKind::Named { tunnel: Some(name) }, _) => {
                *name == tunnel.id || *name == tunnel.name
            }
            (CloudflaredKind::Named { tunnel: None }, Some(config)) => {
                tunnel.config.as_ref() == Some(config)
            }
            (CloudflaredKind::Named { tunnel: None }, None) => tunnel.config.is_some(),
            _ => false,
        }
    }
}

/// Named tunnels first, then what else runs there. `now_ms` is when `facts` were read.
pub fn tunnels(facts: &Facts, remote: RemoteId, now_ms: i64) -> Vec<Tunnel> {
    // One in a container is controlled as that container.
    let on_host = |run: &&Run| {
        let process = facts.processes.get(&run.pid);
        process.is_none_or(|process| process.place == Place::Host)
    };
    let runs: Vec<&Run> = facts.tunnel_runs.iter().filter(on_host).collect();
    let started_at = |run: &Run| facts.started_at(run.pid, now_ms);
    let row = |id: String, provider| Tunnel {
        id: format!("remote:{remote}:{id}"),
        remote_id: Some(remote),
        provider,
        name: None,
        status: TunnelStatus::Active,
        reach: TunnelReach::Public,
        routes: Vec::new(),
        local_port: None,
        managed: false,
        can_start: false,
        // LocalDeck only stops what it started there. A service that runs one can be stopped.
        can_stop: false,
        runs_elsewhere: false,
        allowed_emails: Vec::new(),
        error: None,
        needs_setup: false,
        started_at: None,
        has_log: false,
    };

    let ready = facts.cloudflared.state == ToolState::Ready;
    let mut tunnels: Vec<Tunnel> = facts
        .named_tunnels
        .iter()
        .map(|named| {
            let run = runs.iter().find(|run| run.is_of(named));
            Tunnel {
                name: Some(named.name.clone()),
                status: match run {
                    Some(_) => TunnelStatus::Active,
                    None => TunnelStatus::Stopped,
                },
                routes: named.routes.clone(),
                can_start: run.is_none() && ready && named.has_credentials,
                started_at: run.and_then(|run| started_at(run)),
                ..row(
                    format!("named:{}", named.id),
                    TunnelProvider::CloudflareNamed,
                )
            }
        })
        .collect();
    let of_named = |run: &Run| facts.named_tunnels.iter().any(|named| run.is_of(named));
    for run in runs.iter().filter(|run| !run.own && !of_named(run)) {
        let id = format!("process:{}", run.pid);
        let found = match &run.kind {
            // Its address is only known to itself.
            CloudflaredKind::Quick { service } => Tunnel {
                local_port: service::local_port(service),
                ..row(id, TunnelProvider::CloudflareQuick)
            },
            CloudflaredKind::Named { tunnel } => Tunnel {
                name: tunnel.as_deref().map(clean),
                ..row(id, TunnelProvider::CloudflareNamed)
            },
            CloudflaredKind::Token => row(id, TunnelProvider::CloudflareNamed),
        };
        tunnels.push(Tunnel {
            started_at: started_at(run),
            ..found
        });
    }
    tunnels
}
