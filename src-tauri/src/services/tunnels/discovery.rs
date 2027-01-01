//! Finding the tools and the tunnels LocalDeck didn't start.

use super::overview::{is_own, is_running, Stranger};
use super::supervisor::{State, Tunnels};
use super::types::{
    CloudflaredFacts, CloudflaredKind, CloudflaredProcess, NamedTunnel, TailscaleFacts, ToolPaths,
};
use super::{cloudflared, tailscale};
use crate::engine::raw::RawSocket;
use crate::models::{SignIn, TunnelOverview, TunnelTool};
use crate::platform;
use crate::services::runtime::{lock, ScanResult};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;

/// A quick tunnel found right after its start has no address yet, so it is asked again with the
/// next scans, but not forever.
const MAX_TIMES_ASKED: u8 = 5;

/// What a lookup finds out; a later one includes those before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    /// Something else that must not overlap with a lookup.
    Nothing,
    ThisMachine,
    Account,
}

/// Lets one lookup run at a time.
#[derive(Default)]
pub struct Lookups {
    running: Mutex<Option<Scope>>,
    done: Condvar,
}

/// The right to look; ends with its owner.
pub struct Turn<'a>(&'a Lookups);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *lock(&self.0.running) = None;
        self.0.done.notify_all();
    }
}

impl Lookups {
    /// Waits for a running lookup. `None` when that one has found out all of `scope`.
    fn join(&self, scope: Scope) -> Option<Turn<'_>> {
        let running = lock(&self.running);
        let covered = running.is_some_and(|other| other >= scope);
        let free = self.wait(running);
        (!covered).then(|| self.begin(free, scope))
    }

    /// Waits for a running lookup, then keeps others waiting.
    pub fn turn(&self) -> Turn<'_> {
        self.begin(self.wait(lock(&self.running)), Scope::Nothing)
    }

    fn wait<'a>(&self, running: MutexGuard<'a, Option<Scope>>) -> MutexGuard<'a, Option<Scope>> {
        self.done
            .wait_while(running, |running| running.is_some())
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn begin(&self, mut free: MutexGuard<'_, Option<Scope>>, scope: Scope) -> Turn<'_> {
        *free = Some(scope);
        Turn(self)
    }
}

impl Tunnels {
    /// Where the tools are now: one may have been installed since. May block on first use.
    pub fn tool_paths(&self) -> ToolPaths {
        let replaced = lock(&self.state).paths.clone();
        replaced.unwrap_or_else(|| ToolPaths {
            cloudflared: platform::find_program("cloudflared"),
            tailscale: platform::find_program("tailscale"),
            cloudflared_dir: std::env::home_dir().map(|home| home.join(".cloudflared")),
        })
    }

    /// Asks both tools, and with `account` Cloudflare as well. Blocks; a second caller waits for
    /// the first one's answer if that covers the question.
    pub fn look(self: &Arc<Self>, account: bool) {
        let scope = if account {
            Scope::Account
        } else {
            Scope::ThisMachine
        };
        let Some(_turn) = self.lookups.join(scope) else {
            return;
        };
        let paths = self.tool_paths();
        {
            let mut state = lock(&self.state);
            for stranger in &mut state.strangers {
                stranger.times_asked = 0;
            }
        }
        // Each answer is shown as soon as it is there: the account may take a while.
        thread::scope(|scope| {
            scope.spawn(|| {
                self.look_at_tailscale(&paths);
            });
            self.look_at_cloudflared(&paths, account);
        });
    }

    pub fn look_at_cloudflared(&self, paths: &ToolPaths, account: bool) {
        let ran_before = lock(&self.state).running_here();
        let found = cloudflared::discover(paths, account);
        let mut state = lock(&self.state);
        let running = &ran_before | &state.running_here();
        state.cloudflared = merge(&state.cloudflared, found, &running);
        drop(state);
        self.scans.request();
    }

    /// Returns what Tailscale says now. The entries of LocalDeck's own shares are not kept: they
    /// would look like someone else's once the share has ended.
    pub fn look_at_tailscale(&self, paths: &ToolPaths) -> TailscaleFacts {
        let live_before = lock(&self.state).https_ports();
        let found = tailscale::discover(paths);
        let mut state = lock(&self.state);
        let mut kept = found.clone();
        keep_sign_in(&state.tailscale.tool, &mut kept.tool);
        kept.entries.retain(|entry| {
            let was_own = entry.foreground && live_before.contains(&entry.port);
            !was_own && !is_own(entry, &state.runs)
        });
        state.tailscale = kept;
        drop(state);
        self.scans.request();
        found
    }

    /// Takes over what a scan saw and returns the list for its snapshot.
    pub fn observe(self: &Arc<Self>, scan: &ScanResult) -> TunnelOverview {
        let parents: HashMap<u32, Option<u32>> = scan
            .processes
            .iter()
            .map(|process| (process.pid, process.parent_pid))
            .collect();
        let found = cloudflared::running(&scan.processes);
        let sockets = scan.sockets.as_ref().map_or(&[][..], |s| &s.sockets);

        let mut state = lock(&self.state);
        let running: HashSet<u32> = state.runs.iter().filter_map(|run| run.pid).collect();
        state
            .own_pids
            .retain(|pid| running.contains(pid) || parents.contains_key(pid));
        let strangers = found
            .into_iter()
            .filter(|process| !descends_from(process.pid, &state.own_pids, &parents))
            .map(|process| {
                let known = state.strangers.iter().find(|s| s.process == process);
                known.cloned().unwrap_or(Stranger {
                    process,
                    metrics: None,
                    times_asked: 0,
                })
            })
            .collect();
        state.strangers = strangers;
        for stranger in &mut state.strangers {
            if !needs_asking(stranger) {
                continue;
            }
            let ports = loopback_ports(stranger.process.pid, sockets);
            if !ports.is_empty() {
                stranger.times_asked += 1;
                self.ask(stranger.process.clone(), ports);
            }
        }
        state.overview()
    }

    /// Asks a foreign quick tunnel for its address, off the scanner's thread.
    fn ask(self: &Arc<Self>, process: CloudflaredProcess, ports: Vec<u16>) {
        let tunnels = self.clone();
        thread::spawn(move || {
            let Some(metrics) = ports.into_iter().find_map(cloudflared::metrics) else {
                return;
            };
            let mut state = lock(&tunnels.state);
            let stranger = state.strangers.iter_mut().find(|s| s.process == process);
            let Some(stranger) = stranger.filter(|s| s.metrics.as_ref() != Some(&metrics)) else {
                return;
            };
            stranger.metrics = Some(metrics);
            drop(state);
            tunnels.scans.request();
        });
    }
}

impl State {
    /// The named tunnels that run on this machine, by UUID.
    fn running_here(&self) -> HashSet<String> {
        let runs_here = |tunnel: &&NamedTunnel| self.runs_here(tunnel);
        let named = self.cloudflared.named.iter().filter(runs_here);
        named.map(|tunnel| tunnel.id.clone()).collect()
    }

    /// Whether LocalDeck or anything else runs `tunnel` on this machine.
    pub fn runs_here(&self, tunnel: &NamedTunnel) -> bool {
        let id = super::overview::named_id(&tunnel.id);
        self.runs
            .iter()
            .any(|run| run.id == id && !run.has_failed())
            || self
                .strangers
                .iter()
                .any(|s| is_running(&s.process, tunnel))
    }

    /// The ports LocalDeck's own Tailscale shares listen on, or are about to.
    pub fn https_ports(&self) -> Vec<u16> {
        let live = self.runs.iter().filter(|run| !run.has_failed());
        live.filter_map(|run| run.https_port).collect()
    }
}

/// A lookup doesn't know of a sign-in that is going on, or why the last one failed.
fn keep_sign_in(known: &TunnelTool, found: &mut TunnelTool) {
    if known.sign_in == SignIn::Waiting {
        found.sign_in = SignIn::Waiting;
    } else if found.sign_in == SignIn::Possible {
        found.sign_in_error = known.sign_in_error.clone();
    }
}

/// Without an answer of the account, what it said last stays: names, connections and which tunnels
/// there are. Those it didn't list have been deleted, even if their credentials are still here.
/// The connections it reports for a tunnel in `running` are, or may be, those of this machine.
fn merge(
    known: &CloudflaredFacts,
    mut found: CloudflaredFacts,
    running: &HashSet<String>,
) -> CloudflaredFacts {
    keep_sign_in(&known.tool, &mut found.tool);
    if found.account_checked {
        for tunnel in &mut found.named {
            if running.contains(&tunnel.id) {
                tunnel.edge_connections = 0;
            }
        }
    } else if known.account_checked {
        found.account_checked = true;
        let local = std::mem::take(&mut found.named);
        let listed = known.named.iter().map(|tunnel| {
            let here = local.iter().find(|local| local.id == tunnel.id);
            NamedTunnel {
                routes: here.map(|t| t.routes.clone()).unwrap_or_default(),
                in_local_config: here.is_some_and(|t| t.in_local_config),
                has_credentials: here.is_some_and(|t| t.has_credentials),
                ..tunnel.clone()
            }
        });
        found.named = listed.collect();
    }
    found
}

/// Whether `pid` is one of `ancestors` or was started by one: a tool may be a script around the
/// real program.
fn descends_from(pid: u32, ancestors: &HashSet<u32>, parents: &HashMap<u32, Option<u32>>) -> bool {
    let chain = std::iter::successors(Some(pid), |pid| parents.get(pid).copied().flatten());
    // Bounded: a process list is no consistent tree.
    chain.take(16).any(|pid| ancestors.contains(&pid))
}

fn needs_asking(stranger: &Stranger) -> bool {
    let settled = stranger.metrics.as_ref().is_some_and(|metrics| {
        metrics.quick_hostname.is_some() && metrics.ready_connections.is_some_and(|n| n > 0)
    });
    matches!(stranger.process.kind, CloudflaredKind::Quick { .. })
        && (stranger.times_asked == 0 || !settled && stranger.times_asked < MAX_TIMES_ASKED)
}

fn loopback_ports(pid: u32, sockets: &[RawSocket]) -> Vec<u16> {
    let own = |socket: &&RawSocket| socket.address.is_loopback() && socket.pids.contains(&pid);
    sockets.iter().filter(own).map(|s| s.port).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn named(id: &str, edge_connections: u32) -> NamedTunnel {
        NamedTunnel {
            id: id.into(),
            name: format!("name of {id}"),
            routes: Vec::new(),
            in_local_config: true,
            has_credentials: true,
            edge_connections,
        }
    }

    fn facts(named: Vec<NamedTunnel>, account_checked: bool) -> CloudflaredFacts {
        CloudflaredFacts {
            named,
            account_checked,
            ..Default::default()
        }
    }

    #[test]
    fn a_local_lookup_keeps_what_the_account_said() {
        let known = facts(vec![named("a", 4), named("b", 2)], true);
        let local = facts(vec![named("a", 0), named("deleted", 0)], false);
        let merged = merge(&known, local, &HashSet::new());
        assert!(merged.account_checked);
        assert_eq!(merged.named.len(), 2);
        assert_eq!(merged.named[0].edge_connections, 4);
        assert_eq!(merged.named[1].id, "b");
        assert!(!merged.named[1].has_credentials, "no longer found here");

        let fresh = merge(&merged, facts(vec![named("a", 1)], true), &HashSet::new());
        assert_eq!(
            fresh.named,
            [named("a", 1)],
            "the account has the last word"
        );
    }

    #[test]
    fn connections_of_this_machine_are_not_taken_for_others() {
        let here = HashSet::from(["a".to_string()]);
        let found = facts(vec![named("a", 4), named("b", 4)], true);
        let merged = merge(&facts(vec![], false), found, &here);
        let connections: Vec<_> = merged.named.iter().map(|t| t.edge_connections).collect();
        assert_eq!(connections, [0, 4]);
    }

    #[test]
    fn the_program_behind_an_own_wrapper_script_is_own() {
        let own = HashSet::from([10]);
        let parents = HashMap::from([(10, Some(1)), (11, Some(10)), (20, Some(1)), (30, Some(30))]);
        assert!(descends_from(10, &own, &parents));
        assert!(descends_from(11, &own, &parents));
        assert!(!descends_from(20, &own, &parents));
        assert!(!descends_from(30, &own, &parents), "its own parent");
    }

    #[test]
    fn a_waiting_lookup_runs_only_if_the_first_one_did_not_cover_it() {
        use Scope::{Account, Nothing, ThisMachine};
        for (first, second, runs_again) in [
            (ThisMachine, ThisMachine, false),
            (ThisMachine, Account, true),
            (Account, ThisMachine, false),
            (Account, Account, false),
            (Nothing, ThisMachine, true),
        ] {
            let lookups = Lookups::default();
            let turn = lookups.join(first).expect("nothing is running");
            let (send, answer) = mpsc::channel();
            thread::scope(|scope| {
                scope.spawn(|| send.send(lookups.join(second).is_some()));
                assert!(
                    answer.recv_timeout(Duration::from_millis(30)).is_err(),
                    "waits for the running one"
                );
                drop(turn);
                let ran = answer.recv_timeout(Duration::from_secs(10)).unwrap();
                assert_eq!(ran, runs_again, "{first:?} then {second:?}");
            });
            assert!(
                lookups.join(ThisMachine).is_some(),
                "the turn was given back"
            );
        }
    }
}
