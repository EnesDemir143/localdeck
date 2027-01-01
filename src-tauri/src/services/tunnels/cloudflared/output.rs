//! What cloudflared's log lines mean.

use super::route::route;
use crate::models::TunnelRoute;
use crate::services::tunnels::types::Update;
use serde::Deserialize;

const CONFIGURED: &str = "Updated to new configuration config=";

pub fn parse_line(line: &str) -> Vec<Update> {
    message(line).and_then(update).into_iter().collect()
}

/// The text after `2027-01-01T11:11:28Z INF `.
pub(super) fn message(line: &str) -> Option<&str> {
    let (time, rest) = line.trim().split_once(' ')?;
    let (level, message) = rest.split_once(' ')?;
    (time.ends_with('Z') && matches!(level, "DBG" | "INF" | "WRN" | "ERR")).then_some(message)
}

fn update(message: &str) -> Option<Update> {
    if let Some(config) = message.strip_prefix(CONFIGURED) {
        return routes(config).map(Update::Routes);
    }
    if message.starts_with("Registered tunnel connection") {
        return connection(message).map(Update::Connected);
    }
    // A lost connection says "Retrying" at once and "Connection terminated" when the wait is over.
    // "Unregistered" comes only with an orderly end.
    if message.starts_with("Retrying connection in up to")
        || message.starts_with("Connection terminated")
        || message.starts_with("Unregistered tunnel connection")
    {
        return connection(message).map(Update::Disconnected);
    }
    quick_address(message).map(Update::Url)
}

fn connection(message: &str) -> Option<u8> {
    message
        .split_whitespace()
        .rev()
        .find_map(|field| field.strip_prefix("connIndex="))?
        .parse()
        .ok()
}

/// The address stands alone in its box; other lines only mention the domain.
fn quick_address(message: &str) -> Option<String> {
    let url = message.trim_matches(|c: char| c == '|' || c.is_whitespace());
    let name = url
        .strip_prefix("https://")?
        .strip_suffix(".trycloudflare.com")?;
    let plain = name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    (!name.is_empty() && plain).then(|| url.to_string())
}

#[derive(Deserialize)]
struct RemoteConfig {
    ingress: Option<Vec<RemoteRule>>,
}

#[derive(Deserialize)]
struct RemoteRule {
    #[serde(default)]
    hostname: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    service: String,
}

/// `"{…escaped JSON…}" version=3`. Go escapes the quotes and backslashes of JSON as JSON does.
fn routes(quoted: &str) -> Option<Vec<TunnelRoute>> {
    let json = serde_json::Deserializer::from_str(quoted)
        .into_iter::<String>()
        .next()?
        .ok()?;
    let config: RemoteConfig = serde_json::from_str(&json).ok()?;
    Some(
        config
            .ingress
            .unwrap_or_default()
            .iter()
            .filter_map(|rule| route(&rule.hostname, &rule.path, &rule.service))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded with cloudflared 2026.12.2: a quick tunnel from start to stop.
    const QUICK: &str = "\
2027-01-01T11:11:25Z INF Thank you for trying Cloudflare Tunnel. Doing so, without a Cloudflare account, is a quick way to experiment and try it out. However, be aware that these account-less Tunnels have no uptime guarantee, are subject to the Cloudflare Online Services Terms of Use (https://www.cloudflare.com/website-terms/), and Cloudflare reserves the right to investigate your use of Tunnels for violations of such terms. If you intend to use Tunnels in production you should use a pre-created named tunnel by following: https://developers.cloudflare.com/cloudflare-one/connections/connect-apps
2027-01-01T11:11:25Z INF Requesting new quick Tunnel on trycloudflare.com...
2027-01-01T11:11:28Z INF +--------------------------------------------------------------------------------------------+
2027-01-01T11:11:28Z INF |  Your quick Tunnel has been created! Visit it at (it may take some time to be reachable):  |
2027-01-01T11:11:28Z INF |  https://tan-shut-sheet-seminars.trycloudflare.com                                         |
2027-01-01T11:11:28Z INF +--------------------------------------------------------------------------------------------+
2027-01-01T11:11:29Z INF Registered tunnel connection connIndex=0 connection=9020fae5-fd4b-45b2-a626-3689636b413f event=0 ip=198.41.192.57 key_exchange=X25519MLKEM768 location=fra03 protocol=quic signature_algorithm=ECDSA
2027-01-01T11:12:01Z INF Retrying connection in up to 2s connIndex=0 event=0 ip=198.41.192.57
2027-01-01T11:12:01Z ERR Connection terminated connIndex=0
";

    #[test]
    fn a_quick_tunnel_from_start_to_stop() {
        let updates: Vec<Update> = QUICK.lines().flat_map(parse_line).collect();
        assert_eq!(
            updates,
            [
                Update::Url("https://tan-shut-sheet-seminars.trycloudflare.com".into()),
                Update::Connected(0),
                Update::Disconnected(0),
                Update::Disconnected(0),
            ]
        );
    }

    #[test]
    fn a_lost_connection_names_its_index_after_an_error_text() {
        for line in [
            r#"2027-01-01T11:12:01Z ERR Connection terminated error="timeout: no recent network activity" connIndex=3"#,
            "2027-01-01T11:12:01Z INF Unregistered tunnel connection connIndex=3 event=0 ip=198.41.200.13",
        ] {
            assert_eq!(parse_line(line), [Update::Disconnected(3)], "{line}");
        }
    }

    #[test]
    fn lines_that_only_mention_something_mean_nothing() {
        for line in [
            "",
            "Incorrect Usage: flag provided but not defined: -allowed-mail",
            r#"failed to request quick Tunnel: Post "https://api.trycloudflare.com/tunnel": EOF"#,
            r#"2027-01-01T11:12:01Z ERR failed error="Registered tunnel connection connIndex=1""#,
            "2027-01-01T11:12:01Z INF Registered tunnel connection",
            "2027-01-01T11:12:01Z INF |  https://.trycloudflare.com  |",
            "2027-01-01T11:12:01Z INF Updated to new configuration config=\"{\\\"ingress\\\":\" version=1",
        ] {
            assert_eq!(parse_line(line), [], "{line}");
        }
    }

    #[test]
    fn a_remote_configuration_replaces_the_routes() {
        let line = r#"2027-01-01T11:20:00Z INF Updated to new configuration config="{\"ingress\":[{\"hostname\":\"app.example.com\",\"originRequest\":{\"httpHostHeader\":\"a \\\"b\\\"\"},\"service\":\"http://localhost:3000\"},{\"hostname\":\"app.example.com\",\"path\":\"\\\\.(jpg|png)$\",\"service\":\"https://10.0.0.5\"},{\"service\":\"http_status:404\"}],\"warp-routing\":{\"enabled\":false}}" version=7"#;
        assert_eq!(
            parse_line(line),
            [Update::Routes(vec![
                TunnelRoute {
                    url: "https://app.example.com".into(),
                    service: "http://localhost:3000".into(),
                    local_port: Some(3000),
                },
                TunnelRoute {
                    url: "https://app.example.com".into(),
                    service: "https://10.0.0.5".into(),
                    local_port: None,
                },
            ])]
        );
        let none = r#"2027-01-01T11:20:00Z INF Updated to new configuration config="{\"ingress\":null}" version=8"#;
        assert_eq!(parse_line(none), [Update::Routes(vec![])]);
    }
}
