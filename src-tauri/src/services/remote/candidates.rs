//! Hosts from the user's SSH config that could be added.

use super::ssh::checked_target;
use crate::models::RemoteCandidate;
use crate::platform::tool_output;
use crate::services::tunnels::tailscale;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_HOSTS: usize = 64;
const AT_ONCE: usize = 8;
const MAX_DEPTH: usize = 8;
const MAX_FILE: u64 = 1024 * 1024;

pub fn find(
    ssh: &Path,
    config: &Path,
    tailscale: Option<&Path>,
    added: &HashSet<String>,
) -> Vec<RemoteCandidate> {
    let mut hosts = Vec::new();
    read_hosts(config, config.parent().unwrap_or(config), 0, &mut hosts);
    hosts.truncate(MAX_HOSTS);
    std::thread::scope(|scope| {
        let peers = scope.spawn(|| tailscale.map(peers).unwrap_or_default());
        let mut found = Vec::with_capacity(hosts.len());
        for batch in hosts.chunks(AT_ONCE) {
            let lookups: Vec<_> = batch
                .iter()
                .map(|host| scope.spawn(move || details(ssh, config, host)))
                .collect();
            found.extend(lookups.into_iter().filter_map(|l| l.join().ok()));
        }
        let peers = peers.join().unwrap_or_default();
        for (candidate, host) in found.iter_mut().zip(&hosts) {
            candidate.online = peers.get(&candidate.host_name.to_lowercase()).copied();
            candidate.added = added.contains(host);
        }
        found
    })
}

/// The concrete names after `Host`, in the order of the files.
fn read_hosts(file: &Path, ssh_folder: &Path, depth: usize, hosts: &mut Vec<String>) {
    let small = fs::metadata(file).is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_FILE);
    if depth > MAX_DEPTH || !small {
        return;
    }
    let Ok(text) = fs::read(file) else { return };
    for line in String::from_utf8_lossy(&text).lines() {
        let line = line.trim();
        let end = line.find([' ', '\t', '=']).unwrap_or(line.len());
        let (key, values) = line.split_at(end);
        let values = words(values.trim_start_matches([' ', '\t', '=']));
        if key.eq_ignore_ascii_case("host") {
            for host in values {
                // Patterns and negations name no single host.
                let concrete = !host.contains(['*', '?', '!']) && checked_target(&host).is_ok();
                if concrete && !hosts.contains(&host) {
                    hosts.push(host);
                }
            }
        } else if key.eq_ignore_ascii_case("include") {
            for pattern in values {
                for file in included(&pattern, ssh_folder) {
                    read_hosts(&file, ssh_folder, depth + 1, hosts);
                }
            }
        }
    }
}

/// Splits at spaces outside double quotes; the rest after `#` is a comment.
fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted && word.is_empty() => break,
            c if c.is_whitespace() && !quoted => words.push(std::mem::take(&mut word)),
            c => word.push(c),
        }
    }
    words.push(word);
    words.retain(|word| !word.is_empty());
    words
}

/// Files an `Include` names. Wildcards are understood in the file's name only.
fn included(pattern: &str, ssh_folder: &Path) -> Vec<PathBuf> {
    let path = match pattern.strip_prefix("~/") {
        // The folder is `~/.ssh`.
        Some(rest) => ssh_folder.parent().unwrap_or(ssh_folder).join(rest),
        None => ssh_folder.join(pattern),
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !name.contains(['*', '?']) {
        return vec![path];
    }
    let name = name.into_owned();
    let entries = path.parent().and_then(|folder| fs::read_dir(folder).ok());
    let mut files: Vec<PathBuf> = entries
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let found = entry.file_name();
            let found = found.to_string_lossy();
            !found.starts_with('.') && matches(name.as_bytes(), found.as_bytes())
        })
        .map(|entry| entry.path())
        .collect();
    files.sort();
    files
}

fn matches(pattern: &[u8], text: &[u8]) -> bool {
    match (pattern.split_first(), text.split_first()) {
        (None, None) => true,
        (Some((b'*', rest)), _) => {
            matches(rest, text) || (!text.is_empty() && matches(pattern, &text[1..]))
        }
        (Some((p, rest)), Some((t, text))) => (*p == b'?' || p == t) && matches(rest, text),
        _ => false,
    }
}

/// What `ssh` itself makes of a name, without connecting.
fn details(ssh: &Path, config: &Path, target: &str) -> RemoteCandidate {
    let args = [
        "-F".into(),
        config.into(),
        "-G".into(),
        "--".into(),
        target.into(),
    ];
    let output = tool_output(ssh, &args, &[], TIMEOUT).ok();
    let output = output.filter(|output| output.success);
    let value = |key: &str| {
        let lines = output.as_ref()?.stdout.lines();
        let mut values = lines.filter_map(|line| line.split_once(' '));
        values.find(|(k, _)| *k == key).map(|(_, v)| v.to_string())
    };
    RemoteCandidate {
        target: target.to_string(),
        host_name: value("hostname").unwrap_or_else(|| target.to_string()),
        user: value("user"),
        online: None,
        added: false,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Status {
    backend_state: String,
    #[serde(default)]
    peer: Option<HashMap<String, Peer>>,
}

#[derive(Deserialize)]
#[serde(default, rename_all = "PascalCase")]
#[derive(Default)]
struct Peer {
    #[serde(rename = "DNSName")]
    dns_name: String,
    #[serde(rename = "TailscaleIPs")]
    ips: Option<Vec<String>>,
    online: bool,
}

/// Whether each peer of the tailnet is online, by every name it can be reached with.
fn peers(tailscale: &Path) -> HashMap<String, bool> {
    let args = ["status".into(), "--json".into()];
    let output = tool_output(tailscale, &args, &[tailscale::ENV], TIMEOUT);
    output
        .ok()
        .and_then(|output| peers_of(&output.stdout))
        .unwrap_or_default()
}

fn peers_of(json: &str) -> Option<HashMap<String, bool>> {
    let status: Status = serde_json::from_str(json).ok()?;
    if status.backend_state != "Running" {
        return None;
    }
    let mut names = HashMap::new();
    for peer in status.peer.unwrap_or_default().into_values() {
        let dns_name = peer.dns_name.trim_end_matches('.').to_lowercase();
        let short = dns_name.split('.').next().unwrap_or_default().to_string();
        let ips = peer.ips.unwrap_or_default();
        for name in ips.into_iter().chain([dns_name, short]) {
            names.insert(name, peer.online);
        }
    }
    names.remove("");
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concrete_hosts_from_the_config_and_what_it_includes() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join(".ssh");
        fs::create_dir_all(folder.join("config.d")).unwrap();
        let config = folder.join("config");
        fs::write(
            &config,
            "# Host commented\nInclude config.d/*.conf ~/more missing\n\
             Host web \"db one\" db-1 *.example.com !bad # Host no\n  HostName 10.0.0.1\n\
             host=quick\nHOST\tweb tabbed\nMatch host x\n  User y\nHost -oProxyCommand=x\nHost *\n",
        )
        .unwrap();
        fs::write(folder.join("config.d/b.conf"), "Host b\n").unwrap();
        fs::write(folder.join("config.d/a.conf"), "Host a\nInclude config\n").unwrap();
        fs::write(folder.join("config.d/c.txt"), "Host c\n").unwrap();
        fs::write(home.path().join("more"), "Host more").unwrap();
        let mut hosts = Vec::new();
        read_hosts(&config, &folder, 0, &mut hosts);
        hosts.sort();
        assert_eq!(hosts, ["a", "b", "db-1", "more", "quick", "tabbed", "web"]);

        let mut none = Vec::new();
        read_hosts(&folder.join("nothing"), &folder, 0, &mut none);
        assert!(none.is_empty());
    }

    #[test]
    fn peers_are_known_by_address_and_by_both_names() {
        let json = r#"{"BackendState":"Running","Peer":{"k":{"DNSName":"Web.tail1.ts.net.",
            "TailscaleIPs":["100.64.0.1"],"Online":true},"l":{"DNSName":"","TailscaleIPs":null}}}"#;
        let peers = peers_of(json).unwrap();
        for name in ["web.tail1.ts.net", "web", "100.64.0.1"] {
            assert_eq!(peers.get(name), Some(&true), "{name}");
        }
        assert_eq!(peers.len(), 3);
        // Switched off, what it knows is old.
        assert_eq!(peers_of(&json.replace("Running", "Stopped")), None);
        assert_eq!(
            peers_of(r#"{"BackendState":"Running","Peer":null}"#),
            Some(HashMap::new())
        );
        assert_eq!(peers_of("nonsense"), None);
    }
}
