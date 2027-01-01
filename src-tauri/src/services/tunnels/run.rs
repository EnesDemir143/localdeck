//! One tunnel started by LocalDeck, from the moment it is asked for until it leaves the list.
//! Only state; the processes are handled in `supervisor`.

use super::log::{Log, Source};
use super::types::Update;
use super::{cloudflared, tailscale};
use crate::models::{RemoteId, Tunnel, TunnelProvider, TunnelReach, TunnelRoute, TunnelStatus};
use std::collections::BTreeSet;

const MAX_ERROR_CHARS: usize = 300;

pub struct Run {
    /// Unlike `id`, never used twice: a named tunnel keeps its id from run to run.
    pub serial: u64,
    pub id: String,
    pub provider: TunnelProvider,
    /// Where the tool runs, or for SSH where the port is; `None` is this machine.
    pub remote_id: Option<RemoteId>,
    /// Shared only while Cloudflare Access protects it, which was checked before it was started.
    pub protected: bool,
    /// A private ingress file for this run only, removed with the run.
    pub ingress: Option<tempfile::TempPath>,
    pub name: Option<String>,
    /// What a share leads to, such as `http://localhost:3000`.
    pub origin: Option<String>,
    /// The port of `origin`, which may be bound to an address of the local network.
    pub local_port: Option<u16>,
    /// The port a Tailscale share listens on.
    pub https_port: Option<u16>,
    pub allowed_emails: Vec<String>,
    pub started_at: i64,
    /// From the spawn until the child has been collected; only then may it be signalled.
    pub pid: Option<u32>,
    pub stop_requested: bool,
    /// Why LocalDeck itself ends it. Unlike one the user stops, it stays in the list and says so.
    pub end_reason: Option<String>,
    pub routes: Vec<TunnelRoute>,
    /// Where the tailnet can allow this, if it has to.
    pub setup_url: Option<String>,
    pub log: Log,
    connections: BTreeSet<u8>,
    /// Why it ended without having been asked to.
    error: Option<String>,
}

impl Run {
    pub fn new(serial: u64, id: String, provider: TunnelProvider, started_at: i64) -> Self {
        Self {
            serial,
            id,
            provider,
            remote_id: None,
            protected: false,
            ingress: None,
            name: None,
            origin: None,
            local_port: None,
            https_port: None,
            allowed_emails: Vec::new(),
            started_at,
            pid: None,
            stop_requested: false,
            end_reason: None,
            routes: Vec::new(),
            setup_url: None,
            log: Log::default(),
            connections: BTreeSet::new(),
            error: None,
        }
    }

    /// Whether it shares this port of this machine or remote in the same way.
    pub fn is_share_of(
        &self,
        remote_id: Option<RemoteId>,
        provider: TunnelProvider,
        port: u16,
    ) -> bool {
        self.remote_id == remote_id && self.provider == provider && self.local_port == Some(port)
    }

    pub fn status(&self) -> TunnelStatus {
        if self.error.is_some() {
            TunnelStatus::Failed
        } else if self.stop_requested {
            TunnelStatus::Stopping
        } else if self.is_connected() {
            TunnelStatus::Active
        } else {
            TunnelStatus::Connecting
        }
    }

    /// A share needs an address as well; that of a named tunnel may only be known to Cloudflare.
    fn is_connected(&self) -> bool {
        let named = self.provider == TunnelProvider::CloudflareNamed;
        !self.connections.is_empty() && (named || !self.routes.is_empty())
    }

    pub fn has_failed(&self) -> bool {
        self.error.is_some()
    }

    /// Takes one line of the tool's output. True when the tunnel looks different now.
    pub fn hear(&mut self, line: &str, source: Source, at: i64) -> bool {
        // `ssh` says this when nothing answers at the port. It goes on, so it's never why it ended.
        let harmless = self.provider == TunnelProvider::SshForward && line.starts_with("channel ");
        let source = if harmless { Source::Stdout } else { source };
        self.log.push(line, source, at);
        let updates = match self.provider {
            TunnelProvider::CloudflareQuick | TunnelProvider::CloudflareNamed => {
                cloudflared::parse_line(line)
            }
            TunnelProvider::TailscaleServe | TunnelProvider::TailscaleFunnel => {
                tailscale::parse_line(line)
            }
            // `ssh` says nothing when a port is open; whoever starts it finds out.
            TunnelProvider::SshForward => Vec::new(),
        };
        let mut changed = false;
        for update in updates {
            changed |= self.apply(update);
        }
        changed
    }

    /// True when the tunnel looks different now.
    pub fn apply(&mut self, update: Update) -> bool {
        let before = self.status();
        let mut changed = false;
        match update {
            Update::Url(url) => {
                let route = TunnelRoute {
                    url,
                    service: self.origin.clone().unwrap_or_default(),
                    local_port: self.local_port,
                };
                changed = self.setup_url.take().is_some() || self.routes != [route.clone()];
                self.routes = vec![route];
            }
            Update::Routes(routes) => {
                changed = self.routes != routes;
                self.routes = routes;
            }
            Update::Connected(index) => {
                self.connections.insert(index);
            }
            Update::Disconnected(index) => {
                self.connections.remove(&index);
            }
            Update::Setup(url) => {
                changed = self.setup_url.as_ref() != Some(&url);
                self.setup_url = Some(url);
            }
        }
        changed || self.status() != before
    }

    /// The child ended without having been asked to. `exit_code` is `None` after a signal.
    pub fn fail(&mut self, exit_code: Option<i32>) {
        let complaint = || {
            let complaint = self.log.complaint(exit_code == Some(0))?;
            Some(complaint.chars().take(MAX_ERROR_CHARS).collect())
        };
        let tool = match self.provider {
            // What runs here is `ssh`, which ends with 255 when it loses the connection.
            _ if self.remote_id.is_some() && matches!(exit_code, None | Some(255)) => "ssh",
            TunnelProvider::CloudflareQuick | TunnelProvider::CloudflareNamed => "cloudflared",
            TunnelProvider::TailscaleServe | TunnelProvider::TailscaleFunnel => "tailscale",
            TunnelProvider::SshForward => "ssh",
        };
        self.error = Some(match exit_code {
            _ if self.end_reason.is_some() => self.end_reason.clone().unwrap_or_default(),
            _ if self.setup_url.is_some() => "Your tailnet has to allow this first".to_string(),
            None => format!("Something else ended `{tool}`"),
            Some(code) => complaint().unwrap_or_else(|| match code {
                0 => format!("`{tool}` ended by itself"),
                code => format!("`{tool}` ended with exit code {code}"),
            }),
        });
        self.connections.clear();
    }

    /// Why it has failed.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn tunnel(&self) -> Tunnel {
        let status = self.status();
        Tunnel {
            id: self.id.clone(),
            remote_id: self.remote_id,
            provider: self.provider,
            name: self.name.clone(),
            status,
            reach: match self.provider {
                TunnelProvider::TailscaleServe => TunnelReach::Tailnet,
                TunnelProvider::SshForward => TunnelReach::ThisDevice,
                _ if self.protected => TunnelReach::Access,
                _ if !self.allowed_emails.is_empty() => TunnelReach::Invited,
                _ => TunnelReach::Public,
            },
            routes: self.routes.clone(),
            local_port: self.local_port,
            managed: true,
            can_start: false,
            can_stop: status != TunnelStatus::Stopping,
            runs_elsewhere: false,
            allowed_emails: self.allowed_emails.clone(),
            error: self.error.clone(),
            needs_setup: self.setup_url.is_some(),
            started_at: Some(self.started_at),
            has_log: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn share(provider: TunnelProvider) -> Run {
        Run {
            origin: Some("http://localhost:3000".into()),
            local_port: Some(3000),
            ..Run::new(1, "share:1".into(), provider, 5)
        }
    }

    fn url() -> Update {
        Update::Url("https://quick-fox.trycloudflare.com".into())
    }

    #[test]
    fn a_share_is_active_only_with_an_address_and_a_connection() {
        let mut run = share(TunnelProvider::CloudflareQuick);
        assert!(run.apply(url()), "a new address is worth a scan");
        assert_eq!(run.status(), TunnelStatus::Connecting);
        assert!(run.apply(Update::Connected(0)));
        assert_eq!(run.status(), TunnelStatus::Active);
        assert!(!run.apply(Update::Connected(0)), "said again");
        assert!(!run.apply(url()), "said again");

        let mut early = share(TunnelProvider::CloudflareQuick);
        assert!(!early.apply(Update::Connected(0)));
        assert_eq!(early.status(), TunnelStatus::Connecting);
    }

    #[test]
    fn a_named_tunnel_needs_no_address_and_reconnects() {
        let mut run = Run::new(1, "named:x".into(), TunnelProvider::CloudflareNamed, 5);
        for index in [0, 1, 1] {
            run.apply(Update::Connected(index));
        }
        assert_eq!(run.status(), TunnelStatus::Active);
        assert!(!run.apply(Update::Disconnected(0)), "one is left");
        assert!(!run.apply(Update::Disconnected(0)), "each redial says so");
        assert_eq!(run.status(), TunnelStatus::Active);
        assert!(run.apply(Update::Disconnected(1)));
        assert_eq!(run.status(), TunnelStatus::Connecting);
        assert!(run.apply(Update::Connected(0)));
        assert_eq!(run.status(), TunnelStatus::Active);
    }

    #[test]
    fn an_address_means_the_tailnet_has_allowed_it() {
        let setup = Update::Setup("https://login.tailscale.com/f/serve?node=n".into());
        let mut run = share(TunnelProvider::TailscaleServe);
        assert!(run.apply(setup.clone()));
        assert!(run.tunnel().needs_setup);
        run.apply(Update::Url("https://mac.tail1.ts.net/".into()));
        assert!(!run.tunnel().needs_setup);

        let mut ended = share(TunnelProvider::TailscaleServe);
        ended.apply(setup);
        ended.fail(Some(0));
        let tunnel = ended.tunnel();
        assert_eq!(tunnel.status, TunnelStatus::Failed);
        assert!(tunnel.needs_setup);
    }

    #[test]
    fn stopping_wins_over_a_late_connection() {
        let mut run = share(TunnelProvider::CloudflareQuick);
        run.stop_requested = true;
        run.apply(url());
        run.apply(Update::Connected(0));
        assert_eq!(run.status(), TunnelStatus::Stopping);
        assert!(!run.tunnel().can_stop);
    }

    #[test]
    fn a_failure_says_why_in_one_sentence() {
        let failed = |code| {
            let mut run = share(TunnelProvider::CloudflareQuick);
            let line = "2027-01-01T10:00:00Z ERR failed to request quick Tunnel";
            run.log.push(line, Source::Stderr, 1);
            run.fail(code);
            run.tunnel().error.unwrap()
        };
        assert_eq!(failed(Some(1)), "failed to request quick Tunnel");
        assert_eq!(failed(Some(0)), "`cloudflared` ended by itself");
        assert_eq!(failed(None), "Something else ended `cloudflared`");
        let mut silent = share(TunnelProvider::TailscaleFunnel);
        silent.fail(Some(3));
        assert_eq!(
            silent.tunnel().error.unwrap(),
            "`tailscale` ended with exit code 3"
        );
    }

    #[test]
    fn a_lost_connection_to_a_remote_is_not_blamed_on_its_tool_or_an_idle_port() {
        let remote = |provider, lines: &[&str]| {
            let mut run = Run {
                remote_id: Some(1),
                ..share(provider)
            };
            for line in lines {
                run.hear(line, Source::Stderr, 1);
            }
            run.fail(Some(255));
            run.tunnel().error.unwrap()
        };
        let refused = "channel 2: open failed: connect failed: Connection refused";
        assert_eq!(
            remote(TunnelProvider::SshForward, &[refused]),
            "`ssh` ended with exit code 255"
        );
        let gone = "Timeout, server web not responding.";
        for provider in [TunnelProvider::SshForward, TunnelProvider::CloudflareQuick] {
            assert_eq!(remote(provider, &[gone, refused][..1]), gone);
        }
        assert_eq!(
            remote(TunnelProvider::CloudflareQuick, &[]),
            "`ssh` ended with exit code 255"
        );
    }

    #[test]
    fn invited_visitors_are_not_the_public() {
        let run = Run {
            allowed_emails: vec!["a@example.com".into()],
            ..share(TunnelProvider::CloudflareQuick)
        };
        assert_eq!(run.tunnel().reach, TunnelReach::Invited);
    }
}
