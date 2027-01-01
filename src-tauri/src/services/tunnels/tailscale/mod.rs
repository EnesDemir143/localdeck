//! Tailscale Serve and Funnel through the user's own `tailscale`.

mod discovery;
mod serve_config;

pub use discovery::discover;
pub(crate) use discovery::tool;
pub use serve_config::ServeConfig;

use super::types::{ServeEntry, ToolCommand, Update};
use std::ffi::OsString;
use std::path::Path;

/// The binary inside `Tailscale.app` is also the app; this makes it a command-line tool.
pub(crate) const ENV: (&str, &str) = ("TAILSCALE_BE_CLI", "1");

/// The only ports Funnel listens on.
const FUNNEL_PORTS: [u16; 3] = [443, 8443, 10000];
/// Where Serve goes on when those are taken.
const MORE_SERVE_PORTS: std::ops::RangeInclusive<u16> = 8444..=8463;

/// Serves `origin` in the foreground on `https_port`; publicly with `funnel`.
pub fn share_command(program: &Path, origin: &str, https_port: u16, funnel: bool) -> ToolCommand {
    command(
        program,
        [
            if funnel { "funnel" } else { "serve" }.into(),
            "--yes".into(),
            format!("--https={https_port}").into(),
            origin.into(),
        ],
    )
}

/// Switches one background entry off and leaves every other one alone.
///
/// `serve` does it for Funnel entries too: it takes the Funnel permission away with the last path
/// of a port. The path is given even for `/`, because without one every path of the port goes, and
/// `--yes` would answer the question about that.
pub fn off_command(program: &Path, entry: &ServeEntry) -> ToolCommand {
    let scheme = if entry.route.url.starts_with("http://") {
        "http"
    } else {
        "https"
    };
    command(
        program,
        [
            "serve".into(),
            "--yes".into(),
            format!("--{scheme}={}", entry.port).into(),
            format!("--set-path={}", entry.mount).into(),
            "off".into(),
        ],
    )
}

/// Switches Tailscale on, and prints an address first when someone has to sign in. Without flags it
/// keeps every setting; `tailscale login` would start with an empty profile, and on Linux without the
/// right to change it.
pub fn up_command(program: &Path) -> ToolCommand {
    command(program, ["up".into()])
}

fn command<const N: usize>(program: &Path, args: [OsString; N]) -> ToolCommand {
    ToolCommand {
        program: program.to_path_buf(),
        args: args.into(),
        env: vec![ENV],
        input: None,
    }
}

/// The first port that nothing in the configuration uses. Funnel only works on three of them.
pub fn free_https_port(used: &[u16], funnel: bool) -> Option<u16> {
    FUNNEL_PORTS
        .into_iter()
        .chain(MORE_SERVE_PORTS.filter(|_| !funnel))
        .find(|port| !used.contains(port))
}

/// Both addresses stand alone on their line; anything else with an address in it is help, an error
/// or the local service (`|-- proxy http://…`).
pub fn parse_line(line: &str) -> Vec<Update> {
    let line = line.trim();
    if line.contains(char::is_whitespace) {
        return Vec::new();
    }
    if line.starts_with("https://login.tailscale.com/") {
        return vec![Update::Setup(line.to_string())];
    }
    if is_share_address(line) {
        // Printed only after the daemon has accepted the configuration.
        return vec![Update::Url(line.to_string()), Update::Connected(0)];
    }
    Vec::new()
}

/// `https://host.tailnet.ts.net[:port]/`, or the same under a tailnet's own domain. A share is
/// always mounted at `/`, so an address with a path is a link to some page.
fn is_share_address(text: &str) -> bool {
    let Some(authority) = text
        .strip_prefix("https://")
        .and_then(|rest| rest.strip_suffix('/'))
    else {
        return false;
    };
    let (host, port) = authority.split_once(':').unwrap_or((authority, "443"));
    port.parse::<u16>().is_ok()
        && host.contains('.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        && host != "tailscale.com"
        && !host.ends_with(".tailscale.com")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{TunnelReach, TunnelRoute};

    fn args(command: &ToolCommand) -> Vec<&str> {
        command.args.iter().map(|a| a.to_str().unwrap()).collect()
    }

    fn entry(url: &str, port: u16, mount: &str, reach: TunnelReach) -> ServeEntry {
        ServeEntry {
            host: "mac.tail1234.ts.net".into(),
            port,
            mount: mount.into(),
            reach,
            route: TunnelRoute {
                url: url.into(),
                service: "http://127.0.0.1:3000".into(),
                local_port: Some(3000),
            },
            foreground: false,
        }
    }

    #[test]
    fn shares_run_in_the_foreground_as_a_command_line_tool() {
        let serve = share_command(
            Path::new("/bin/tailscale"),
            "http://localhost:3000",
            8443,
            false,
        );
        assert_eq!(
            args(&serve),
            ["serve", "--yes", "--https=8443", "http://localhost:3000"]
        );
        assert_eq!(serve.env, [("TAILSCALE_BE_CLI", "1")]);
        let funnel = share_command(
            Path::new("/bin/tailscale"),
            "http://localhost:3000",
            443,
            true,
        );
        assert_eq!(
            args(&funnel),
            ["funnel", "--yes", "--https=443", "http://localhost:3000"]
        );
    }

    #[test]
    fn switching_off_names_the_path_so_that_other_paths_of_the_port_stay() {
        let program = Path::new("/bin/tailscale");
        let root = entry(
            "https://mac.tail1234.ts.net:8443/",
            8443,
            "/",
            TunnelReach::Public,
        );
        assert_eq!(
            args(&off_command(program, &root)),
            ["serve", "--yes", "--https=8443", "--set-path=/", "off"]
        );
        let http = entry(
            "http://mac.tail1234.ts.net/docs/",
            80,
            "/docs/",
            TunnelReach::Tailnet,
        );
        assert_eq!(
            args(&off_command(program, &http)),
            ["serve", "--yes", "--http=80", "--set-path=/docs/", "off"]
        );
    }

    #[test]
    fn funnel_never_gets_a_port_it_cannot_listen_on() {
        assert_eq!(free_https_port(&[], true), Some(443));
        assert_eq!(free_https_port(&[443, 80], true), Some(8443));
        assert_eq!(free_https_port(&[443, 8443, 10000], true), None);
        assert_eq!(
            free_https_port(&[443, 8443, 10000, 8444], false),
            Some(8445)
        );
        let all: Vec<u16> = FUNNEL_PORTS.into_iter().chain(MORE_SERVE_PORTS).collect();
        assert_eq!(free_https_port(&all, false), None);
    }

    fn updates(output: &str) -> Vec<Update> {
        output.lines().flat_map(parse_line).collect()
    }

    fn online(url: &str) -> Vec<Update> {
        vec![Update::Url(url.into()), Update::Connected(0)]
    }

    #[test]
    fn reads_the_address_of_a_running_share() {
        assert_eq!(
            updates(
                "Available within your tailnet:\n\n\
                 https://mac.tail1234.ts.net/\n\
                 |-- proxy http://localhost:3000\n\n\
                 Press Ctrl+C to exit.\n"
            ),
            online("https://mac.tail1234.ts.net/")
        );
        assert_eq!(
            updates(
                "Available on the internet:\n\n\
                 https://mac.tail1234.ts.net:8443/\n\
                 |-- proxy https+insecure://localhost:3000\n\n\
                 Press Ctrl+C to exit.\n"
            ),
            online("https://mac.tail1234.ts.net:8443/")
        );
        assert_eq!(
            updates("https://mac.corp.example.com:10000/\n"),
            online("https://mac.corp.example.com:10000/")
        );
    }

    #[test]
    fn asks_for_setup_when_the_tailnet_has_not_allowed_it() {
        assert_eq!(
            updates(
                "\nServe is not enabled on your tailnet.\nTo enable, visit:\n\n         \
                 https://login.tailscale.com/f/serve?node=nABC\n\n"
            ),
            [Update::Setup(
                "https://login.tailscale.com/f/serve?node=nABC".into()
            )]
        );
    }

    #[test]
    fn errors_and_help_contain_no_address_of_a_share() {
        let output = "\
Funnel not available; HTTPS must be enabled. See https://tailscale.com/s/https.
Funnel not available; \"funnel\" node attribute not set. See https://tailscale.com/s/no-funnel.
Access denied: serve config denied

Use 'sudo tailscale serve --yes --https=443 http://localhost:3000'.
To not require root, use 'sudo tailscale set --operator=$USER' once.
Please see https://tailscale.com/kb/1242/tailscale-serve for more information.
https://tailscale.com/
https://tailscale.com/kb/1242/tailscale-serve
https://login.tailscale.com.example.com/f/serve
|-- proxy https://other.tail1234.ts.net/
error: listener already exists for port 443
try `tailscale serve --help` for usage info
";
        assert_eq!(updates(output), []);
    }
}
