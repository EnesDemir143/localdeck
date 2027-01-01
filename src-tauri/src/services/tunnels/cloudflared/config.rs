//! The little LocalDeck needs from cloudflared's `config.yml`.
//! Adapted from PortKiller, MIT; see THIRD_PARTY_NOTICES.md

use super::route::route;
use crate::models::TunnelRoute;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 1 << 20;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Config {
    /// UUID or name.
    pub tunnel: Option<String>,
    pub credentials_file: Option<PathBuf>,
    pub routes: Vec<TunnelRoute>,
}

/// The file cloudflared itself would use in `dir`.
pub(super) fn read_from(dir: &Path) -> Option<Config> {
    ["config.yml", "config.yaml"]
        .iter()
        .find_map(|name| read(&dir.join(name)))
}

pub(super) fn read(path: &Path) -> Option<Config> {
    // Opening a pipe would wait for its other end.
    if !path.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(parse(&String::from_utf8_lossy(&bytes)))
}

#[derive(Default)]
struct Rule {
    hostname: String,
    path: String,
    service: String,
}

// ponytail: block style only. `{…}` and `[…]` rules, anchors and multi-line values are not read;
// a YAML crate would be the next step.
fn parse(source: &str) -> Config {
    let mut config = Config::default();
    let mut rules: Vec<Rule> = Vec::new();
    let mut in_ingress = false;
    // Columns tell the keys of a rule from those nested in its `originRequest`.
    let mut top_column = None;
    let mut dash_column = None;
    let mut key_column = None;

    for line in source.trim_start_matches('\u{feff}').lines() {
        let mut text = line.trim_start();
        let mut column = line.len() - text.len();
        if text.is_empty() || text.starts_with('#') || text.starts_with("---") {
            continue;
        }
        let dash = text == "-" || text.starts_with("- ");
        if dash && in_ingress && *dash_column.get_or_insert(column) == column {
            rules.push(Rule::default());
            let first_key = text[1..].trim_start();
            if first_key.is_empty() || first_key.starts_with('#') {
                key_column = None;
                continue;
            }
            column += text.len() - first_key.len();
            key_column = Some(column);
            text = first_key;
        } else if !dash && *top_column.get_or_insert(column) == column {
            let Some((key, value)) = entry(text) else {
                continue;
            };
            in_ingress = key == "ingress";
            match key {
                "tunnel" if !value.is_empty() => config.tunnel = Some(value),
                "credentials-file" if !value.is_empty() => {
                    config.credentials_file = Some(value.into());
                }
                _ => {}
            }
            continue;
        }
        if !in_ingress || *key_column.get_or_insert(column) != column {
            continue;
        }
        if let (Some(rule), Some((key, value))) = (rules.last_mut(), entry(text)) {
            match key {
                "hostname" => rule.hostname = value,
                "path" => rule.path = value,
                "service" => rule.service = value,
                _ => {}
            }
        }
    }
    config.routes = rules
        .iter()
        .filter_map(|rule| route(&rule.hostname, &rule.path, &rule.service))
        .collect();
    config
}

/// `key: value`. A colon without a space after it belongs to the text, as in `http://x`.
fn entry(text: &str) -> Option<(&str, String)> {
    let (key, value) = text.split_once(':')?;
    if !value.is_empty() && !value.starts_with(char::is_whitespace) {
        return None;
    }
    Some((key.trim().trim_matches(['"', '\'']), scalar(value.trim())))
}

/// A value without its quotes and the comment after it.
fn scalar(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let Some(quote) = chars.next_if(|c| matches!(c, '"' | '\'')) else {
        let comment = text
            .char_indices()
            .find(|&(at, c)| c == '#' && (at == 0 || text[..at].ends_with(char::is_whitespace)));
        return text[..comment.map_or(text.len(), |(at, _)| at)]
            .trim_end()
            .to_string();
    };
    let mut value = String::new();
    while let Some(c) = chars.next() {
        if c == '\\' && quote == '"' {
            value.extend(chars.next());
        } else if c != quote {
            value.push(c);
        } else if quote == '\'' && chars.next_if_eq(&'\'').is_some() {
            value.push('\'');
        } else {
            break;
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(config: &Config) -> Vec<(&str, &str)> {
        config
            .routes
            .iter()
            .map(|r| (r.url.as_str(), r.service.as_str()))
            .collect()
    }

    #[test]
    fn reads_a_usual_config() {
        let config = parse(
            "tunnel: 6ff42ae2-765d-4adf-8112-31c55c1551ef\r\n\
             credentials-file: /home/me/.cloudflared/6ff42ae2-765d-4adf-8112-31c55c1551ef.json\r\n\
             \r\n\
             ingress:\r\n  - hostname: app.example.com\r\n    service: http://localhost:3000\r\n  - service: http_status:404\r\n",
        );
        assert_eq!(
            config.tunnel.as_deref(),
            Some("6ff42ae2-765d-4adf-8112-31c55c1551ef")
        );
        assert!(config.credentials_file.is_some());
        assert_eq!(
            urls(&config),
            [("https://app.example.com", "http://localhost:3000")]
        );
        assert_eq!(config.routes[0].local_port, Some(3000));
    }

    #[test]
    fn survives_comments_quotes_and_odd_indentation() {
        let config = parse(
            r#"---
# tunnel: old
"tunnel": 'it''s mine' # comment
ingress:   # rules
# at the left edge
- hostname: "a.example.com" # first
  service: http://localhost:3000/#/home   # not in the address
-     service: 'http://localhost:4000'
      path: "/api"
      hostname: b.example.com
-
    hostname: c.example.com
    originRequest:
      service: nested
      ipRules:
      - hostname: nested.example.com
    service: https://localhost
- hostname: "*"
  service: http://localhost:1
- service: http_status:404
warp-routing:
  enabled: true
originRequest:
  hostname: not-a-rule.example.com
"#,
        );
        assert_eq!(config.tunnel.as_deref(), Some("it's mine"));
        assert_eq!(
            urls(&config),
            [
                ("https://a.example.com", "http://localhost:3000/#/home"),
                ("https://b.example.com/api", "http://localhost:4000"),
                ("https://c.example.com", "https://localhost"),
            ]
        );
    }

    #[test]
    fn a_config_without_a_tunnel_or_rules_is_empty() {
        for source in [
            "",
            "ingress:\ntunnel:\n",
            "url: http://localhost:3000",
            "::\n- -",
        ] {
            assert_eq!(parse(source), Config::default(), "{source:?}");
        }
    }
}
