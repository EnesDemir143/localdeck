//! Addresses on the user's own domain, and whether Cloudflare Access protects them.

use super::cloudflared::{self, Account, Routed, Verdict};
use super::outside::Outside;
use super::overview::named_id;
use super::run::Run;
use super::supervisor::{State, Tunnels};
use super::types::NamedTunnel;
use super::{not_found, origin_of, program};
use crate::error::{AppError, AppResult};
use crate::models::{DomainCheck, DomainShareRequest, PortInfo, TunnelProvider, TunnelRoute};
use crate::persistence::DomainShare;
use crate::services::runtime::{lock, unix_ms, Runtime};
use std::path::Path;
use std::sync::Arc;
use std::thread;

/// Cloudflare puts the user's account in the place of `:account`.
const ACCESS_SETTINGS: &str = "https://dash.cloudflare.com/?to=/:account/one/access/apps";

fn unknown_address() -> AppError {
    AppError::InvalidInput("This address has not been set up yet".to_string())
}

/// cloudflared writes into the domain it is signed in for, whatever it was asked.
fn wrong_domain(asked: &str, made: &str) -> AppError {
    let message = match made.strip_prefix(asked).and_then(|rest| rest.strip_prefix('.')) {
        Some(domain) => format!(
            "`cloudflared` is signed in for `{domain}`, so Cloudflare made the DNS record `{made}` instead. Nothing is shared. Delete that record in Cloudflare's dashboard under DNS, and use an address that ends in `.{domain}`."
        ),
        None => format!(
            "Cloudflare made the DNS record `{made}` instead. Nothing is shared. Delete that record in Cloudflare's dashboard under DNS."
        ),
    };
    AppError::InvalidInput(message)
}

impl Runtime {
    /// Use these instead of the browser, the internet and the usual times (tests).
    pub fn set_outside(&self, outside: Outside) {
        *lock(&self.tunnels.outside) = Arc::new(outside);
    }

    /// Takes over the addresses LocalDeck made, for the list.
    pub(super) fn load_domains(&self) -> AppResult<()> {
        let domains = lock(&self.db).list_domain_shares()?;
        lock(&self.tunnels.state).domains = domains;
        Ok(())
    }

    fn domain(&self, host_name: &str) -> AppResult<DomainShare> {
        let host_name = cloudflared::clean_host_name(host_name)?;
        let domain = lock(&self.db).domain_share(&host_name)?;
        domain.ok_or_else(unknown_address)
    }

    /// Reserves the address in the user's account: a tunnel and a DNS record. Nothing is connected.
    pub fn prepare_domain(&self, host_name: &str) -> AppResult<DomainCheck> {
        let host_name = cloudflared::clean_host_name(host_name)?;
        let _one_at_a_time = lock(&self.tunnels.preparing);
        let (tool, paths) = self.cloudflared();
        let program = program(&tool, paths.cloudflared, "cloudflared")?;
        let dir = paths.cloudflared_dir.unwrap_or_default();
        let certificate = cloudflared::certificate(&dir).ok_or_else(|| {
            AppError::ToolUnavailable("Sign in to your Cloudflare account first".to_string())
        })?;
        let account = Account {
            program: &program,
            certificate: &certificate,
        };

        let tunnel_name = cloudflared::tunnel_name(&host_name);
        let (tunnel_id, made_now) = self.tunnel_for(&account, &dir, &host_name, &tunnel_name)?;
        let routed = match account.route(&tunnel_id, &host_name)? {
            Routed::To { name, new } if name == host_name => Ok(new),
            Routed::To { name, .. } => Err(wrong_domain(&host_name, &name)),
            // Left from an earlier attempt.
            Routed::Taken { name: Some(name) } if name != host_name => {
                Err(wrong_domain(&host_name, &name))
            }
            Routed::Taken { .. } => Err(AppError::InvalidInput(format!(
                "`{host_name}` already has a DNS record. Choose another address, or delete the record in Cloudflare's dashboard first."
            ))),
            Routed::Refused(reason) => Err(AppError::ToolUnavailable(reason)),
        };
        if routed.is_err() && made_now {
            if let Err(err) = account.delete(&tunnel_id) {
                tracing::warn!(%err, "could not delete a tunnel that leads nowhere");
            }
        }
        let new_record = routed?;

        lock(&self.db).add_domain_share(&host_name, &tunnel_id, unix_ms())?;
        self.load_domains()?;
        self.tunnels.list_named(tunnel_id, tunnel_name);
        if new_record {
            thread::sleep(self.tunnels.outside().dns_delay);
        }
        self.check_domain(&host_name)
    }

    /// The tunnel of an address, and whether it was made just now.
    fn tunnel_for(
        &self,
        account: &Account,
        dir: &Path,
        host_name: &str,
        tunnel_name: &str,
    ) -> AppResult<(String, bool)> {
        let stored = lock(&self.db).domain_share(host_name)?;
        let listed = account.list()?;
        let mut live = listed.iter().filter(|tunnel| !tunnel.is_deleted());
        let found = live.find(|tunnel| {
            let is_stored = |domain: &DomainShare| domain.tunnel_id == tunnel.id;
            stored.as_ref().is_some_and(is_stored) || tunnel.name == tunnel_name
        });
        let Some(found) = found else {
            return Ok((account.create(tunnel_name)?, true));
        };
        if !dir.join(format!("{}.json", found.id)).is_file() {
            return Err(AppError::InvalidInput(format!(
                "Your account already has the tunnel `{}`, but this machine has no credentials for it. Delete it in Cloudflare's dashboard, or choose another address.",
                found.name
            )));
        }
        Ok((found.id.clone(), false))
    }

    /// Visits an address LocalDeck made, without signing in. Any other is refused.
    pub fn check_domain(&self, host_name: &str) -> AppResult<DomainCheck> {
        let domain = self.domain(host_name)?;
        let verdict = self.tunnels.check(&domain);
        Ok(DomainCheck {
            host_name: domain.host_name,
            protected: matches!(verdict, Verdict::Protected { .. }),
            message: match verdict {
                Verdict::Protected { .. } => None,
                Verdict::Open(message) | Verdict::Unknown(message) => Some(message),
            },
            checked_at: unix_ms(),
        })
    }

    /// Opens Cloudflare's dashboard where the rule is made.
    pub fn open_access_settings(&self) -> AppResult<()> {
        (self.tunnels.outside().open_url)(ACCESS_SETTINGS)
    }

    /// Returns the tunnel's id.
    pub fn share_on_domain(&self, request: DomainShareRequest) -> AppResult<String> {
        let snapshot = self.snapshot();
        let port = snapshot.ports.iter().find(|p| p.id == request.port_id);
        let port = port.ok_or_else(|| AppError::PortNotFound {
            id: request.port_id.clone(),
        })?;
        let origin = origin_of(port)?;
        let domain = DomainShare {
            protected: request.protected,
            local_port: Some(port.port),
            local_host_header: request.local_host_header,
            ..self.domain(&request.host_name)?
        };
        // Look first: a failed attempt must not change what a running share goes back to.
        self.cloudflared();
        lock(&self.tunnels.state).startable(&named_id(&domain.tunnel_id))?;
        // Before the check: whoever asked for protection once doesn't get a public page later by
        // running it from the list.
        lock(&self.db).update_domain_share(&domain)?;
        self.load_domains()?;
        self.run_on_domain(&domain, port, origin)
    }

    /// Runs a stored address again, with the port it had.
    pub(super) fn run_domain(&self, domain: &DomainShare) -> AppResult<()> {
        let Some(local_port) = domain.local_port else {
            return Err(AppError::InvalidInput(
                "This address has not been shared yet. Share a port with it first.".to_string(),
            ));
        };
        let snapshot = self.snapshot();
        let mut ports = snapshot.ports.iter().filter(|p| p.port == local_port);
        let port: Option<&PortInfo> = ports
            .clone()
            .find(|port| port.url.is_some())
            .or_else(|| ports.next());
        let port = port.ok_or_else(|| {
            AppError::InvalidInput(format!(
                "Nothing listens on port {local_port}. Start the project first."
            ))
        })?;
        self.run_on_domain(domain, port, origin_of(port)?)?;
        Ok(())
    }

    fn run_on_domain(
        &self,
        domain: &DomainShare,
        port: &PortInfo,
        origin: &str,
    ) -> AppResult<String> {
        let (tool, paths) = self.cloudflared();
        let program = program(&tool, paths.cloudflared, "cloudflared")?;
        let id = named_id(&domain.tunnel_id);
        let header = domain.local_host_header;
        let (command, ingress) = if domain.protected {
            let (team, audience) = match self.tunnels.check(domain) {
                Verdict::Protected { team, audience } => (team, audience),
                Verdict::Open(reason) | Verdict::Unknown(reason) => {
                    return Err(AppError::InvalidInput(reason));
                }
            };
            let (command, path) = cloudflared::protected_command(
                &program,
                &domain.tunnel_id,
                &domain.host_name,
                origin,
                header,
                &team,
                &audience,
            )?;
            (command, Some(path))
        } else {
            (
                cloudflared::domain_command(&program, &domain.tunnel_id, origin, header),
                None,
            )
        };

        let mut state = lock(&self.tunnels.state);
        // The check took a while.
        state.startable(&id)?;
        let serial = state.next_serial();
        let provider = TunnelProvider::CloudflareNamed;
        let mut run = Run::new(serial, id.clone(), provider, unix_ms());
        run.name = Some(domain.host_name.clone());
        run.origin = Some(origin.to_string());
        run.local_port = Some(port.port);
        run.protected = domain.protected;
        run.ingress = ingress;
        run.routes = vec![TunnelRoute {
            url: format!("https://{}", domain.host_name),
            service: origin.to_string(),
            local_port: Some(port.port),
        }];
        // Only a failed one can be left.
        state.runs.retain(|run| run.id != id);
        state.add(run)?;
        drop(state);
        self.tunnels.start(serial, &command)?;
        if domain.protected {
            self.tunnels.watch(serial, domain.clone());
        }
        Ok(id)
    }
}

impl State {
    /// The named tunnel with this id, if it can be run on this machine and doesn't yet.
    pub fn startable(&self, id: &str) -> AppResult<&NamedTunnel> {
        let mut named = self.cloudflared.named.iter();
        let named = named
            .find(|tunnel| named_id(&tunnel.id) == id)
            .ok_or_else(|| not_found(id))?;
        if self.runs_here(named) {
            return Err(AppError::InvalidInput(
                "This tunnel already runs on this machine".to_string(),
            ));
        }
        if !named.has_credentials {
            return Err(AppError::ToolUnavailable(
                "This machine has no credentials for this tunnel".to_string(),
            ));
        }
        Ok(named)
    }
}

impl Tunnels {
    pub fn outside(&self) -> Arc<Outside> {
        lock(&self.outside).clone()
    }

    /// Lists a tunnel that was just made: a lookup on this machine alone takes one that the account
    /// didn't name for deleted.
    fn list_named(&self, id: String, name: String) {
        // One that began earlier doesn't know of it.
        let _turn = self.lookups.turn();
        let mut state = lock(&self.state);
        let named = &mut state.cloudflared.named;
        match named.iter_mut().find(|tunnel| tunnel.id == id) {
            Some(tunnel) => tunnel.has_credentials = true,
            None => named.push(NamedTunnel {
                id,
                name,
                routes: Vec::new(),
                in_local_config: false,
                has_credentials: true,
                edge_connections: 0,
            }),
        }
        drop(state);
        self.scans.request();
    }

    /// Blocks. A share that is open although it should be protected is ended, whoever asked.
    fn check(self: &Arc<Self>, domain: &DomainShare) -> Verdict {
        let visit = (self.outside().visit)(&domain.host_name);
        let verdict = cloudflared::judge(&domain.host_name, &visit);
        if matches!(verdict, Verdict::Open(_)) {
            let id = named_id(&domain.tunnel_id);
            let mut state = lock(&self.state);
            let run = state.runs.iter_mut().find(|run| {
                // One that the user is stopping is not to come back as failed.
                run.id == id && run.protected && !run.has_failed() && !run.stop_requested
            });
            if let Some(run) = run {
                run.end_reason = Some(format!(
                    "Cloudflare Access no longer protects {}, so LocalDeck stopped sharing it.",
                    domain.host_name
                ));
                self.end(run);
                drop(state);
                self.scans.request();
            }
        }
        verdict
    }

    /// Checks a protected share again and again until it ends.
    fn watch(self: &Arc<Self>, serial: u64, domain: DomainShare) {
        let tunnels = self.clone();
        let check_every = self.outside().check_every;
        thread::spawn(move || loop {
            tunnels.check(&domain);
            let is_shared = |state: &mut State| {
                let mut runs = state.runs.iter();
                runs.any(|run| run.serial == serial && !run.has_failed())
            };
            let (state, waited) = tunnels
                .changed
                .wait_timeout_while(lock(&tunnels.state), check_every, is_shared)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            drop(state);
            if !waited.timed_out() {
                return;
            }
        });
    }
}
