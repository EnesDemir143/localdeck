//! The installed `cloudflared` and the named tunnels this machine and the account know.

use super::config::{self, Config};
use crate::models::{Platform, ToolState, TunnelTool};
use crate::platform::tool_output;
use crate::services::tunnels::types::{CloudflaredFacts, NamedTunnel, ToolPaths};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(15);

/// Blocking. Asks the Cloudflare account only when `account` is set.
pub fn discover(paths: &ToolPaths, account: bool) -> CloudflaredFacts {
    let mut tool = match &paths.cloudflared {
        Some(program) => installed(program),
        None => missing(Platform::current()),
    };
    let Some(dir) = &paths.cloudflared_dir else {
        return CloudflaredFacts {
            tool,
            ..Default::default()
        };
    };

    let mut listed = None;
    if let Some(program) = &paths.cloudflared {
        let certificate = dir.join("cert.pem");
        if account && tool.state == ToolState::Ready && certificate.is_file() {
            listed = ask_account(program, &certificate);
            if listed.is_none() {
                tool.message = Some(
                    "Cloudflare did not list your tunnels. Only those set up on this machine are shown."
                        .to_string(),
                );
            }
        }
    }
    CloudflaredFacts {
        tool,
        account_checked: listed.is_some(),
        named: merge(
            credential_ids(dir),
            listed.unwrap_or_default(),
            config::read_from(dir),
            dir,
        ),
    }
}

fn missing(platform: Platform) -> TunnelTool {
    TunnelTool {
        state: ToolState::Missing,
        version: None,
        message: Some("cloudflared is not installed.".to_string()),
        fix_command: (platform == Platform::Macos).then(|| "brew install cloudflared".to_string()),
        ..TunnelTool::default()
    }
}

fn installed(program: &Path) -> TunnelTool {
    match tool_output(program, &["--version".into()], &[], TIMEOUT) {
        Ok(output) if output.success => TunnelTool {
            state: ToolState::Ready,
            version: version(&output.stdout),
            message: None,
            fix_command: None,
            ..TunnelTool::default()
        },
        _ => TunnelTool {
            state: ToolState::NotReady,
            version: None,
            message: Some("cloudflared is installed but does not run.".to_string()),
            fix_command: None,
            ..TunnelTool::default()
        },
    }
}

/// `cloudflared version 2026.12.2 (built 2026-12-17T13:15:26Z)`
fn version(output: &str) -> Option<String> {
    let rest = output.trim().strip_prefix("cloudflared version ")?;
    rest.split_whitespace().next().map(str::to_string)
}

#[derive(Deserialize)]
struct AccountTunnel {
    id: String,
    name: String,
    /// The year 1 for a tunnel that exists.
    #[serde(default)]
    deleted_at: String,
    connections: Option<Vec<AccountConnection>>,
}

#[derive(Deserialize)]
struct AccountConnection {
    /// Lost a moment ago.
    #[serde(default)]
    is_pending_reconnect: bool,
}

impl AccountTunnel {
    fn is_deleted(&self) -> bool {
        !self.deleted_at.is_empty() && !self.deleted_at.starts_with("0001-")
    }
}

fn ask_account(program: &Path, certificate: &Path) -> Option<Vec<AccountTunnel>> {
    let args: [OsString; 9] = [
        "tunnel".into(),
        "--config".into(),
        "/dev/null".into(),
        "--origincert".into(),
        certificate.into(),
        "list".into(),
        // To tell a leftover credentials file from one of another account.
        "--show-deleted".into(),
        "--output".into(),
        "json".into(),
    ];
    let output = tool_output(program, &args, &[], TIMEOUT).ok()?;
    if !output.success {
        return None;
    }
    parse_list(&output.stdout)
}

/// A warning may come before the list; no tunnels at all is `null`.
fn parse_list(output: &str) -> Option<Vec<AccountTunnel>> {
    let mut rest = output;
    while !rest.is_empty() {
        if rest.starts_with('[') || rest.starts_with("null") {
            if let Ok(list) = serde_json::from_str::<Option<Vec<AccountTunnel>>>(rest) {
                return Some(list.unwrap_or_default());
            }
        }
        rest = rest.split_once('\n')?.1;
    }
    None
}

/// cloudflared names a credentials file after its tunnel, so the secret in it is never read.
fn credential_ids(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter_map(|path| credentials_id(&path))
        .collect()
}

fn credentials_id(path: &Path) -> Option<String> {
    if path.extension()? != "json" {
        return None;
    }
    uuid(path.file_stem()?.to_str()?)
}

/// `text` in lower case, if it is a UUID.
fn uuid(text: &str) -> Option<String> {
    let groups = text.split('-').map(str::len);
    let is_uuid =
        groups.eq([8, 4, 4, 4, 12]) && text.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit());
    is_uuid.then(|| text.to_ascii_lowercase())
}

fn merge(
    local: Vec<String>,
    listed: Vec<AccountTunnel>,
    config: Option<Config>,
    dir: &Path,
) -> Vec<NamedTunnel> {
    let mut tunnels: BTreeMap<String, NamedTunnel> = local
        .into_iter()
        .map(|id| {
            let tunnel = NamedTunnel {
                has_credentials: true,
                ..unnamed(&id)
            };
            (id, tunnel)
        })
        .collect();

    let mut deleted = Vec::new();
    for found in listed {
        let id = found.id.to_ascii_lowercase();
        if found.is_deleted() {
            tunnels.remove(&id);
            deleted.push(id);
            continue;
        }
        let tunnel = tunnels.entry(id).or_insert_with_key(|id| unnamed(id));
        tunnel.name = found.name;
        let connections = found.connections.iter().flatten();
        tunnel.edge_connections = connections.filter(|c| !c.is_pending_reconnect).count() as u32;
    }

    if let Some(config) = config {
        apply_config(&mut tunnels, config, &deleted, dir);
    }

    let mut tunnels: Vec<NamedTunnel> = tunnels.into_values().collect();
    tunnels.sort_by_cached_key(|tunnel| tunnel.name.to_lowercase());
    tunnels
}

fn apply_config(
    tunnels: &mut BTreeMap<String, NamedTunnel>,
    config: Config,
    deleted: &[String],
    dir: &Path,
) {
    let Some(reference) = config.tunnel else {
        return;
    };
    let credentials = config.credentials_file.map(|path| expand_home(path, dir));
    // A name can be resolved without the account when the credentials file is given too.
    let id = uuid(&reference)
        .or_else(|| credentials.as_deref().and_then(credentials_id))
        .or_else(|| {
            tunnels
                .values()
                .find(|tunnel| tunnel.name == reference)
                .map(|tunnel| tunnel.id.clone())
        });
    let Some(id) = id.filter(|id| !deleted.contains(id)) else {
        return;
    };
    let tunnel = tunnels.entry(id).or_insert_with_key(|id| unnamed(id));
    if tunnel.name == tunnel.id {
        tunnel.name = reference;
    }
    tunnel.routes = config.routes;
    tunnel.in_local_config = true;
    if let Some(credentials) = credentials {
        // cloudflared looks nowhere else then.
        tunnel.has_credentials = credentials.is_file();
    }
}

/// `dir` is `~/.cloudflared`.
fn expand_home(path: PathBuf, dir: &Path) -> PathBuf {
    match (path.strip_prefix("~"), dir.parent()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path,
    }
}

/// Known by its id only.
fn unnamed(id: &str) -> NamedTunnel {
    NamedTunnel {
        id: id.to_string(),
        name: id.to_string(),
        routes: Vec::new(),
        in_local_config: false,
        has_credentials: false,
        edge_connections: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use tempfile::TempDir;

    const LOCAL: &str = "6ff42ae2-765d-4adf-8112-31c55c1551ef";
    const REMOTE: &str = "aaaaaaaa-0000-4000-8000-000000000001";
    const DELETED: &str = "bbbbbbbb-0000-4000-8000-000000000002";

    /// A stand-in `cloudflared` that runs `list` for the account, and a `.cloudflared` folder.
    struct Machine {
        home: TempDir,
        paths: ToolPaths,
    }

    impl Machine {
        fn new(list: &str) -> Self {
            let home = tempfile::tempdir().unwrap();
            let dir = home.path().join(".cloudflared");
            fs::create_dir(&dir).unwrap();
            let program = home.path().join("cloudflared");
            let script = format!(
                "#!/bin/sh\nif [ \"$1\" = --version ]; then\n\
                 echo 'cloudflared version 2026.12.2 (built 2026-12-17T13:15:26Z)'; exit 0; fi\n\
                 echo \"$@\" > '{}'\n{list}\n",
                home.path().join("asked").display()
            );
            // Written by another process: on Linux, a file still open for writing in a child that
            // another test just forked can't be run.
            let written = Command::new("/bin/sh")
                .args(["-c", r#"printf %s "$1" > "$0" && chmod +x "$0""#])
                .args([program.as_os_str(), script.as_ref()])
                .status()
                .unwrap();
            assert!(written.success());
            let paths = ToolPaths {
                cloudflared: Some(program),
                cloudflared_dir: Some(dir),
                ..Default::default()
            };
            Self { home, paths }
        }

        fn file(&self, name: &str, content: &str) -> &Self {
            fs::write(self.home.path().join(".cloudflared").join(name), content).unwrap();
            self
        }

        fn asked(&self) -> Option<String> {
            fs::read_to_string(self.home.path().join("asked")).ok()
        }
    }

    fn account_list() -> String {
        format!(
            r#"echo 'Your version is outdated [see the notes]' ; cat <<'END'
[
  {{"id":"{LOCAL}","name":"zeta","created_at":"2026-01-01T00:00:00Z","deleted_at":"0001-01-01T00:00:00Z",
    "connections":[{{"colo_name":"fra03","id":"x","is_pending_reconnect":false}},
                   {{"colo_name":"fra06","id":"y","is_pending_reconnect":true}}]}},
  {{"id":"{REMOTE}","name":"Alpha","deleted_at":"0001-01-01T00:00:00Z","connections":null}},
  {{"id":"{DELETED}","name":"gone","deleted_at":"2026-05-01T00:00:00Z","connections":[]}}
]
END"#
        )
    }

    #[test]
    fn without_cloudflared_the_local_tunnels_are_still_known() {
        let mut machine = Machine::new("");
        machine.file(&format!("{LOCAL}.json"), "not even JSON");
        machine.paths.cloudflared = None;
        let facts = discover(&machine.paths, true);
        assert_eq!(facts.tool.state, ToolState::Missing);
        assert!(!facts.account_checked);
        assert_eq!(facts.named.len(), 1);
        assert!(facts.named[0].has_credentials);
    }

    #[test]
    fn homebrew_is_suggested_on_macos_only() {
        assert_eq!(
            missing(Platform::Macos).fix_command.as_deref(),
            Some("brew install cloudflared")
        );
        assert_eq!(missing(Platform::Linux).fix_command, None);
    }

    #[test]
    fn a_tool_that_does_not_run_is_not_ready() {
        let machine = Machine::new("");
        let program = machine.paths.cloudflared.as_ref().unwrap();
        fs::write(program, "#!/bin/sh\nexit 1\n").unwrap();
        let tool = discover(&machine.paths, false).tool;
        assert_eq!((tool.state, tool.version), (ToolState::NotReady, None));
    }

    #[test]
    fn the_account_is_asked_only_on_request_and_with_a_certificate() {
        let machine = Machine::new("echo '[]'");
        let facts = discover(&machine.paths, true);
        assert_eq!(facts.tool.version.as_deref(), Some("2026.12.2"));
        assert!(!facts.account_checked);
        assert_eq!(facts.tool.message, None);

        machine.file("cert.pem", "");
        assert!(!discover(&machine.paths, false).account_checked);
        assert_eq!(machine.asked(), None);

        assert!(discover(&machine.paths, true).account_checked);
        let asked = machine.asked().unwrap();
        assert!(asked.starts_with("tunnel --config /dev/null --origincert "));
        assert!(asked.ends_with("list --show-deleted --output json\n"));
    }

    #[test]
    fn account_files_and_config_make_one_list() {
        let machine = Machine::new(&account_list());
        machine
            .file("cert.pem", "")
            .file(&format!("{}.json", LOCAL.to_uppercase()), "{}")
            .file(&format!("{DELETED}.json"), "{}")
            .file("notes.json", "{}")
            .file(
                "config.yaml",
                "tunnel: zeta\ningress:\n  - hostname: z.example.com\n    service: http://localhost:3000\n  - service: http_status:404\n",
            );
        let facts = discover(&machine.paths, true);
        assert!(facts.account_checked);
        let [alpha, zeta] = &facts.named[..] else {
            panic!("{:?}", facts.named);
        };
        assert_eq!((alpha.id.as_str(), alpha.name.as_str()), (REMOTE, "Alpha"));
        assert!(!alpha.has_credentials && !alpha.in_local_config);

        assert_eq!((zeta.id.as_str(), zeta.name.as_str()), (LOCAL, "zeta"));
        assert!(zeta.has_credentials && zeta.in_local_config);
        assert_eq!(zeta.edge_connections, 1);
        assert_eq!(zeta.routes[0].url, "https://z.example.com");
        assert_eq!(zeta.routes[0].local_port, Some(3000));
    }

    #[test]
    fn a_failed_account_lookup_keeps_what_is_known_here() {
        let machine = Machine::new("echo '[broken'; echo 'Unauthorized' >&2; exit 1");
        machine
            .file("cert.pem", "")
            .file(&format!("{LOCAL}.json"), "{}");
        let facts = discover(&machine.paths, true);
        assert_eq!(facts.tool.state, ToolState::Ready);
        assert!(facts.tool.message.is_some());
        assert!(!facts.account_checked);
        assert_eq!(facts.named.len(), 1);
    }

    #[test]
    fn the_config_names_its_tunnel_without_the_account() {
        let machine = Machine::new("");
        machine.file(&format!("{LOCAL}.json"), "{}").file(
            "config.yml",
            &format!("tunnel: laptop\ncredentials-file: ~/.cloudflared/{LOCAL}.json\n"),
        );
        let named = discover(&machine.paths, false).named;
        assert_eq!(named.len(), 1);
        assert_eq!(
            (named[0].id.as_str(), named[0].name.as_str()),
            (LOCAL, "laptop")
        );
        assert!(named[0].in_local_config && named[0].has_credentials);
    }

    #[test]
    fn a_deleted_tunnel_stays_out_even_when_the_config_names_it() {
        let machine = Machine::new(&account_list());
        machine
            .file("cert.pem", "")
            .file("config.yml", &format!("tunnel: {DELETED}\n"));
        let named = discover(&machine.paths, true).named;
        assert!(named.iter().all(|tunnel| tunnel.id != DELETED));
    }

    #[test]
    fn reads_an_empty_account_and_refuses_other_output() {
        assert_eq!(parse_list("null\n").map(|l| l.len()), Some(0));
        assert_eq!(parse_list("warning\n[]\n").map(|l| l.len()), Some(0));
        assert!(parse_list("No tunnels were found").is_none());
        assert!(parse_list("").is_none());
    }
}
