//! Everything known about the tunnels of this machine, merged into the list the UI shows.

use super::run::Run;
use super::service::local_port;
use super::types::{
    CloudflaredFacts, CloudflaredKind, CloudflaredMetrics, CloudflaredProcess, NamedTunnel,
    ServeEntry, TailscaleFacts,
};
use crate::models::{
    ToolState, Tunnel, TunnelOverview, TunnelProvider, TunnelReach, TunnelRoute, TunnelStatus,
};
use crate::persistence::DomainShare;

/// A cloudflared process that LocalDeck didn't start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stranger {
    pub process: CloudflaredProcess,
    /// Quick tunnels only: what it says about itself, and how often it was asked.
    pub metrics: Option<CloudflaredMetrics>,
    pub times_asked: u8,
}

pub struct Known<'a> {
    pub runs: &'a [Run],
    pub cloudflared: &'a CloudflaredFacts,
    pub strangers: &'a [Stranger],
    pub tailscale: &'a TailscaleFacts,
    pub domains: &'a [DomainShare],
}

/// `tunnel_id` is the UUID.
pub fn named_id(tunnel_id: &str) -> String {
    format!("named:{tunnel_id}")
}

pub fn serve_id(entry: &ServeEntry) -> String {
    format!("tailscale:{}:{}{}", entry.host, entry.port, entry.mount)
}

/// Whether `process` runs `tunnel`. Without a name it takes the tunnel of the local config.
pub fn is_running(process: &CloudflaredProcess, tunnel: &NamedTunnel) -> bool {
    match &process.kind {
        CloudflaredKind::Named { tunnel: Some(run) } => *run == tunnel.id || *run == tunnel.name,
        CloudflaredKind::Named { tunnel: None } => tunnel.in_local_config,
        CloudflaredKind::Quick { .. } | CloudflaredKind::Token => false,
    }
}

/// The id of the row a foreign process belongs to.
pub fn process_id(process: &CloudflaredProcess, named: &[NamedTunnel]) -> String {
    match named.iter().find(|tunnel| is_running(process, tunnel)) {
        Some(tunnel) => named_id(&tunnel.id),
        None => format!("process:{}", process.pid),
    }
}

/// Whether `entry` is the configuration of one of LocalDeck's own running shares.
pub fn is_own(entry: &ServeEntry, runs: &[Run]) -> bool {
    runs.iter().any(|run| {
        // Until the address is known, the port has to do: Serve gives it to one session only.
        let same_host = run.routes.first().is_none_or(|route| {
            let host = route.url.split_once("://").map_or("", |(_, rest)| rest);
            host.split([':', '/']).next() == Some(entry.host.as_str())
        });
        !run.has_failed() && run.https_port == Some(entry.port) && same_host
    })
}

pub fn overview(known: &Known) -> TunnelOverview {
    let named = &known.cloudflared.named;
    let shares = known.runs.iter().filter(|run| {
        let listed = |tunnel: &NamedTunnel| named_id(&tunnel.id) == run.id;
        !named.iter().any(listed)
    });
    let strangers = known.strangers.iter().filter(|stranger| {
        let listed = |tunnel: &NamedTunnel| is_running(&stranger.process, tunnel);
        !named.iter().any(listed)
    });
    let entries = known.tailscale.entries.iter();
    let mut tunnels: Vec<Tunnel> = shares
        .map(Run::tunnel)
        .chain(named.iter().map(|tunnel| named_row(known, tunnel)))
        .chain(strangers.map(process_row))
        .chain(entries.filter(|e| !is_own(e, known.runs)).map(serve_row))
        .collect();
    tunnels.sort_by_cached_key(|tunnel| {
        let idle = matches!(tunnel.status, TunnelStatus::Stopped | TunnelStatus::Failed);
        let name = tunnel.name.as_ref().map(|name| name.to_lowercase());
        (
            idle,
            name.is_none(),
            name,
            tunnel.local_port,
            tunnel.id.clone(),
        )
    });
    TunnelOverview {
        tunnels,
        cloudflared: known.cloudflared.tool.clone(),
        tailscale: known.tailscale.tool.clone(),
        account_checked: known.cloudflared.account_checked,
    }
}

fn named_row(known: &Known, named: &NamedTunnel) -> Tunnel {
    let id = named_id(&named.id);
    let domain = known.domains.iter().find(|d| d.tunnel_id == named.id);
    let startable = known.cloudflared.tool.state == ToolState::Ready
        && named.has_credentials
        // Nothing is known to lead to before the first share.
        && domain.is_none_or(|domain| domain.local_port.is_some());
    let (name, routes) = match domain {
        Some(domain) => (&domain.host_name, vec![domain_route(domain)]),
        None => (&named.name, named.routes.clone()),
    };
    if let Some(run) = known.runs.iter().find(|run| run.id == id) {
        let mut tunnel = run.tunnel();
        tunnel.can_start = run.has_failed() && startable;
        if run.has_failed() {
            tunnel.reach = TunnelReach::Public;
        }
        if tunnel.routes.is_empty() {
            tunnel.routes = routes;
        }
        return tunnel;
    }
    let mut processes = known.strangers.iter().map(|stranger| &stranger.process);
    let process = processes.find(|process| is_running(process, named));
    Tunnel {
        name: Some(name.clone()),
        status: match process {
            Some(_) => TunnelStatus::Active,
            None => TunnelStatus::Stopped,
        },
        routes,
        local_port: domain.and_then(|domain| domain.local_port),
        can_start: process.is_none() && startable,
        can_stop: process.is_some(),
        runs_elsewhere: process.is_none() && named.edge_connections > 0,
        started_at: process.and_then(|p| p.started_at),
        ..foreign(id, TunnelProvider::CloudflareNamed, TunnelReach::Public)
    }
}

fn domain_route(domain: &DomainShare) -> TunnelRoute {
    let port = domain.local_port;
    TunnelRoute {
        url: format!("https://{}", domain.host_name),
        service: port.map_or_else(String::new, |port| format!("http://localhost:{port}")),
        local_port: port,
    }
}

fn process_row(stranger: &Stranger) -> Tunnel {
    let Stranger {
        process, metrics, ..
    } = stranger;
    let id = format!("process:{}", process.pid);
    let named = foreign(id, TunnelProvider::CloudflareNamed, TunnelReach::Public);
    let tunnel = match &process.kind {
        CloudflaredKind::Quick { service } => {
            let hostname = metrics.as_ref().and_then(|m| m.quick_hostname.as_ref());
            let local_port = local_port(service);
            Tunnel {
                provider: TunnelProvider::CloudflareQuick,
                status: match metrics.as_ref().and_then(|m| m.ready_connections) {
                    Some(0) => TunnelStatus::Connecting,
                    _ => TunnelStatus::Active,
                },
                routes: hostname
                    .map(|hostname| TunnelRoute {
                        url: format!("https://{hostname}"),
                        service: service.clone(),
                        local_port,
                    })
                    .into_iter()
                    .collect(),
                local_port,
                ..named
            }
        }
        CloudflaredKind::Named { tunnel } => Tunnel {
            name: tunnel.clone(),
            ..named
        },
        CloudflaredKind::Token => named,
    };
    Tunnel {
        started_at: process.started_at,
        ..tunnel
    }
}

fn serve_row(entry: &ServeEntry) -> Tunnel {
    let provider = match entry.reach {
        TunnelReach::Tailnet => TunnelProvider::TailscaleServe,
        _ => TunnelProvider::TailscaleFunnel,
    };
    Tunnel {
        routes: vec![entry.route.clone()],
        local_port: entry.route.local_port,
        can_stop: !entry.foreground,
        ..foreign(serve_id(entry), provider, entry.reach)
    }
}

/// A running tunnel that LocalDeck didn't start.
fn foreign(id: String, provider: TunnelProvider, reach: TunnelReach) -> Tunnel {
    Tunnel {
        id,
        remote_id: None,
        provider,
        name: None,
        status: TunnelStatus::Active,
        reach,
        routes: Vec::new(),
        local_port: None,
        managed: false,
        can_start: false,
        can_stop: true,
        runs_elsewhere: false,
        allowed_emails: Vec::new(),
        error: None,
        needs_setup: false,
        started_at: None,
        has_log: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::TunnelTool;

    fn named(id: &str, name: &str) -> NamedTunnel {
        NamedTunnel {
            id: id.into(),
            name: name.into(),
            routes: vec![TunnelRoute {
                url: format!("https://{name}.example.com"),
                service: "http://localhost:3000".into(),
                local_port: Some(3000),
            }],
            in_local_config: false,
            has_credentials: true,
            edge_connections: 0,
        }
    }

    fn cloudflared(named: Vec<NamedTunnel>) -> CloudflaredFacts {
        CloudflaredFacts {
            tool: TunnelTool {
                state: ToolState::Ready,
                ..Default::default()
            },
            named,
            account_checked: true,
        }
    }

    fn process(pid: u32, kind: CloudflaredKind) -> Stranger {
        Stranger {
            process: CloudflaredProcess {
                pid,
                started_at: Some(7),
                kind,
            },
            metrics: None,
            times_asked: 0,
        }
    }

    fn run_of(name: Option<&str>) -> CloudflaredKind {
        CloudflaredKind::Named {
            tunnel: name.map(Into::into),
        }
    }

    fn serve(port: u16, foreground: bool) -> ServeEntry {
        ServeEntry {
            host: "mac.tail1.ts.net".into(),
            port,
            mount: "/".into(),
            reach: TunnelReach::Tailnet,
            route: TunnelRoute {
                url: format!("https://mac.tail1.ts.net:{port}/"),
                service: "http://127.0.0.1:3000".into(),
                local_port: Some(3000),
            },
            foreground,
        }
    }

    fn serve_run(port: u16) -> Run {
        let mut run = Run::new(1, "share:1".into(), TunnelProvider::TailscaleServe, 1);
        run.https_port = Some(port);
        run
    }

    fn list(
        runs: &[Run],
        cloudflared: &CloudflaredFacts,
        strangers: &[Stranger],
        entries: Vec<ServeEntry>,
    ) -> Vec<Tunnel> {
        let tailscale = TailscaleFacts {
            entries,
            ..Default::default()
        };
        overview(&Known {
            runs,
            cloudflared,
            strangers,
            tailscale: &tailscale,
            domains: &[],
        })
        .tunnels
    }

    #[test]
    fn a_process_marks_its_named_tunnel_by_name_id_or_local_config() {
        let mut facts = cloudflared(vec![named("u-1", "plane"), named("u-2", "blog")]);
        facts.named[1].in_local_config = true;
        facts.named[0].edge_connections = 4;
        for (kind, row) in [
            (run_of(Some("plane")), "named:u-1"),
            (run_of(Some("u-1")), "named:u-1"),
            (run_of(None), "named:u-2"),
        ] {
            let tunnels = list(&[], &facts, &[process(40, kind)], vec![]);
            assert_eq!(tunnels.len(), 2, "one row per named tunnel");
            assert_eq!(tunnels[0].id, row, "the running one is first");
            assert_eq!(tunnels[0].status, TunnelStatus::Active);
            assert!(!tunnels[0].managed && tunnels[0].can_stop && !tunnels[0].can_start);
            assert!(!tunnels[0].runs_elsewhere, "it runs here");
        }
    }

    #[test]
    fn connections_without_a_process_here_mean_it_runs_elsewhere() {
        let mut facts = cloudflared(vec![named("u-1", "plane")]);
        facts.named[0].edge_connections = 4;
        let idle = &list(&[], &facts, &[], vec![])[0];
        assert!(idle.runs_elsewhere && idle.can_start && !idle.can_stop);
        assert_eq!(idle.status, TunnelStatus::Stopped);

        facts.named[0].has_credentials = false;
        assert!(!list(&[], &facts, &[], vec![])[0].can_start);
    }

    #[test]
    fn processes_without_a_known_name_have_their_own_rows() {
        let quick = process(
            50,
            CloudflaredKind::Quick {
                service: "http://localhost:5173".into(),
            },
        );
        let token = process(51, CloudflaredKind::Token);
        let other = process(52, run_of(Some("other")));
        let tunnels = list(
            &[],
            &cloudflared(vec![]),
            &[quick.clone(), token, other],
            vec![],
        );
        let ids: Vec<_> = tunnels.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["process:52", "process:51", "process:50"]);
        assert_eq!(tunnels[0].name.as_deref(), Some("other"));
        assert_eq!(tunnels[2].local_port, Some(5173));
        assert!(tunnels[2].routes.is_empty());

        let row = process_row(&Stranger {
            metrics: Some(CloudflaredMetrics {
                quick_hostname: Some("fox.trycloudflare.com".into()),
                ready_connections: Some(0),
            }),
            ..quick
        });
        assert_eq!(row.routes[0].url, "https://fox.trycloudflare.com");
        assert_eq!(row.status, TunnelStatus::Connecting);
    }

    #[test]
    fn the_entry_of_an_own_share_is_not_listed_again() {
        let none = cloudflared(vec![]);
        let entries = || vec![serve(443, true), serve(8443, false)];
        let tunnels = list(&[serve_run(443)], &none, &[], entries());
        let ids: Vec<_> = tunnels.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["share:1", "tailscale:mac.tail1.ts.net:8443/"]);

        let all = list(&[], &none, &[], entries());
        assert_eq!(all.len(), 2);
        let foreground = all.iter().find(|t| t.id.contains(":443")).unwrap();
        assert!(!foreground.can_stop, "ends with the command that holds it");

        let mut elsewhere = serve_run(443);
        elsewhere.routes = vec![serve(443, true).route];
        elsewhere.routes[0].url = "https://other.tail1.ts.net/".into();
        assert!(!is_own(&serve(443, true), &[elsewhere]));
    }

    #[test]
    fn an_own_run_of_a_named_tunnel_takes_its_row_and_keeps_the_known_routes() {
        let facts = cloudflared(vec![named("u-1", "plane")]);
        let id = || "named:u-1".to_string();
        let mut run = Run::new(1, id(), TunnelProvider::CloudflareNamed, 1);
        let tunnels = list(std::slice::from_ref(&run), &facts, &[], vec![]);
        assert_eq!(tunnels.len(), 1);
        assert!(tunnels[0].managed && !tunnels[0].can_start);
        assert_eq!(tunnels[0].routes, facts.named[0].routes);

        run.fail(Some(1));
        let failed = &list(&[run], &facts, &[], vec![])[0];
        assert!(failed.can_start && failed.can_stop, "retry or dismiss");
    }
    #[test]
    fn an_address_of_localdeck_is_listed_with_its_name_and_port() {
        let facts = cloudflared(vec![named("u-1", "localdeck-app-example-com")]);
        let mut domain = DomainShare {
            host_name: "app.example.com".into(),
            tunnel_id: "u-1".into(),
            protected: true,
            local_port: None,
            local_host_header: false,
        };
        let row = |domain: &DomainShare, runs: &[Run], strangers: &[Stranger]| {
            let known = Known {
                runs,
                cloudflared: &facts,
                strangers,
                tailscale: &TailscaleFacts::default(),
                domains: std::slice::from_ref(domain),
            };
            overview(&known).tunnels.remove(0)
        };
        let unused = row(&domain, &[], &[]);
        assert_eq!(unused.name.as_deref(), Some("app.example.com"));
        assert_eq!(unused.routes[0].url, "https://app.example.com");
        assert!(!unused.can_start, "there is no port to lead to");

        domain.local_port = Some(3000);
        let stopped = row(&domain, &[], &[]);
        assert_eq!(stopped.local_port, Some(3000));
        assert!(stopped.can_start);
        assert_eq!(stopped.reach, TunnelReach::Public);
        let foreign = row(&domain, &[], &[process(40, run_of(Some("u-1")))]);
        assert_eq!(foreign.reach, TunnelReach::Public, "nobody checks it");

        let mut run = Run::new(1, "named:u-1".into(), TunnelProvider::CloudflareNamed, 1);
        run.protected = true;
        assert_eq!(
            row(&domain, std::slice::from_ref(&run), &[]).reach,
            TunnelReach::Access
        );
        run.fail(Some(1));
        assert_eq!(row(&domain, &[run], &[]).reach, TunnelReach::Public);
    }
}
