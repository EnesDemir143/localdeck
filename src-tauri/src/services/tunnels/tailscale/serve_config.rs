//! The Serve configuration as `tailscale serve status --json` prints it: `ServeConfig` in
//! Tailscale's `ipn/serve.go`. `Services` have addresses of their own and are left out.

use crate::models::{TunnelReach, TunnelRoute};
use crate::services::tunnels::{service::local_port, types::ServeEntry};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ServeConfig {
    #[serde(rename = "TCP")]
    tcp: BTreeMap<u16, TcpPort>,
    /// By `host:port`.
    web: BTreeMap<String, WebServer>,
    allow_funnel: BTreeMap<String, bool>,
    /// What running `tailscale serve` commands hold, by session.
    foreground: BTreeMap<String, ServeConfig>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct TcpPort {
    #[serde(rename = "HTTP")]
    http: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WebServer {
    /// By path. An empty Go map is `null`.
    handlers: Option<BTreeMap<String, Handler>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Handler {
    /// Empty for files, texts and redirects.
    proxy: String,
}

impl ServeConfig {
    /// Every address that leads to a local service, background ones first.
    pub fn entries(&self) -> Vec<ServeEntry> {
        let mut entries = Vec::new();
        for (config, foreground) in self.parts() {
            for (host_port, server) in &config.web {
                let Some((host, port)) = split_host_port(host_port) else {
                    continue;
                };
                let http = config.tcp.get(&port).is_some_and(|tcp| tcp.http);
                let reach = if self.funnels(host_port) {
                    TunnelReach::Public
                } else {
                    TunnelReach::Tailnet
                };
                for (mount, handler) in server.handlers.iter().flatten() {
                    if handler.proxy.is_empty() {
                        continue;
                    }
                    let service = full_service(&handler.proxy);
                    entries.push(ServeEntry {
                        host: host.to_string(),
                        port,
                        mount: mount.clone(),
                        reach,
                        route: TunnelRoute {
                            url: url(http, host, port, mount),
                            local_port: local_port(&service),
                            service,
                        },
                        foreground,
                    });
                }
            }
        }
        entries
    }

    /// Ports a new share can't or mustn't take, ascending. A Funnel permission counts even without
    /// a service behind it: Tailscale would apply it to whatever is served there next.
    pub fn used_ports(&self) -> Vec<u16> {
        let mut ports: Vec<u16> = self
            .parts()
            .flat_map(|(config, _)| {
                let funnel = config.allow_funnel.iter().filter(|(_, allowed)| **allowed);
                config
                    .tcp
                    .keys()
                    .copied()
                    .chain(funnel.filter_map(|(key, _)| Some(split_host_port(key)?.1)))
            })
            .collect();
        ports.sort_unstable();
        ports.dedup();
        ports
    }

    /// The background configuration, then each session's, with whether it is one.
    fn parts(&self) -> impl Iterator<Item = (&ServeConfig, bool)> {
        std::iter::once((self, false)).chain(self.foreground.values().map(|config| (config, true)))
    }

    /// Like Tailscale's `HasFunnelForTarget`: a permission counts wherever it stands.
    fn funnels(&self, host_port: &str) -> bool {
        self.parts()
            .any(|(config, _)| config.allow_funnel.get(host_port) == Some(&true))
    }
}

fn split_host_port(host_port: &str) -> Option<(&str, u16)> {
    let (host, port) = host_port.rsplit_once(':')?;
    Some((host, port.parse().ok()?))
}

fn url(http: bool, host: &str, port: u16, mount: &str) -> String {
    match (http, port) {
        (true, 80) => format!("http://{host}{mount}"),
        (true, _) => format!("http://{host}:{port}{mount}"),
        (false, 443) => format!("https://{host}{mount}"),
        (false, _) => format!("https://{host}:{port}{mount}"),
    }
}

/// The configuration may also hold `3000` or `localhost:3000`, which Tailscale reads as HTTP.
fn full_service(proxy: &str) -> String {
    if proxy.contains("://") || proxy.starts_with("unix:") {
        proxy.to_string()
    } else if proxy.parse::<u16>().is_ok() {
        format!("http://127.0.0.1:{proxy}")
    } else {
        format!("http://{proxy}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(json: &str) -> ServeConfig {
        serde_json::from_str(json).unwrap()
    }

    /// URL, service, local port, public, foreground.
    fn rows(config: &ServeConfig) -> Vec<(String, String, Option<u16>, bool, bool)> {
        config
            .entries()
            .into_iter()
            .map(|e| {
                let public = e.reach == TunnelReach::Public;
                (
                    e.route.url,
                    e.route.service,
                    e.route.local_port,
                    public,
                    e.foreground,
                )
            })
            .collect()
    }

    fn row(
        url: &str,
        service: &str,
        port: Option<u16>,
        public: bool,
        foreground: bool,
    ) -> (String, String, Option<u16>, bool, bool) {
        (url.into(), service.into(), port, public, foreground)
    }

    #[test]
    fn lists_every_web_address_of_the_background_configuration() {
        let config = config(
            r#"{
              "TCP": {"80": {"HTTP": true}, "443": {"HTTPS": true}, "8443": {"HTTPS": true}},
              "Web": {
                "mac.tail1234.ts.net:80": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:5173"}}},
                "mac.tail1234.ts.net:443": {"Handlers": {
                  "/": {"Proxy": "http://localhost:3000"},
                  "/api": {"Proxy": "https+insecure://localhost:8080/v1", "AcceptAppCaps": ["example.com/cap/x"]}
                }},
                "mac.tail1234.ts.net:8443": {"Handlers": {"/": {"Proxy": "http://[::1]:4000"}}}
              },
              "AllowFunnel": {"mac.tail1234.ts.net:443": false, "mac.tail1234.ts.net:8443": true},
              "FromTheFuture": {"x": [1]}
            }"#,
        );
        assert_eq!(
            rows(&config),
            [
                row(
                    "https://mac.tail1234.ts.net/",
                    "http://localhost:3000",
                    Some(3000),
                    false,
                    false
                ),
                row(
                    "https://mac.tail1234.ts.net/api",
                    "https+insecure://localhost:8080/v1",
                    Some(8080),
                    false,
                    false
                ),
                row(
                    "http://mac.tail1234.ts.net/",
                    "http://127.0.0.1:5173",
                    Some(5173),
                    false,
                    false
                ),
                row(
                    "https://mac.tail1234.ts.net:8443/",
                    "http://[::1]:4000",
                    Some(4000),
                    true,
                    false
                ),
            ]
        );
        assert_eq!(config.used_ports(), [80, 443, 8443]);
    }

    #[test]
    fn sessions_are_foreground_and_keep_their_own_reach() {
        let config = config(
            r#"{
              "TCP": {"443": {"HTTPS": true}},
              "Web": {"mac.tail1234.ts.net:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3000"}}}},
              "Foreground": {
                "aaaa": {
                  "TCP": {"8443": {"HTTPS": true}},
                  "Web": {"mac.tail1234.ts.net:8443": {"Handlers": {"/": {"Proxy": "http://localhost:4000"}}}},
                  "AllowFunnel": {"mac.tail1234.ts.net:8443": true}
                },
                "bbbb": {
                  "TCP": {"8080": {"HTTP": true}},
                  "Web": {"mac.tail1234.ts.net:8080": {"Handlers": {"/": {"Proxy": "http://localhost:5000"}}}}
                }
              }
            }"#,
        );
        assert_eq!(
            rows(&config),
            [
                row(
                    "https://mac.tail1234.ts.net/",
                    "http://127.0.0.1:3000",
                    Some(3000),
                    false,
                    false
                ),
                row(
                    "https://mac.tail1234.ts.net:8443/",
                    "http://localhost:4000",
                    Some(4000),
                    true,
                    true
                ),
                row(
                    "http://mac.tail1234.ts.net:8080/",
                    "http://localhost:5000",
                    Some(5000),
                    false,
                    true
                ),
            ]
        );
        assert_eq!(config.used_ports(), [443, 8080, 8443]);
    }

    #[test]
    fn what_is_no_route_still_occupies_its_port() {
        let config = config(
            r#"{
              "TCP": {
                "443": {"HTTPS": true},
                "5432": {"TCPForward": "localhost:5432", "TerminateTLS": "mac.tail1234.ts.net", "ProxyProtocol": 2},
                "8443": {"HTTPS": true}
              },
              "Web": {
                "mac.tail1234.ts.net:443": {"Handlers": {
                  "/files/": {"Path": "/srv/files"},
                  "/health": {"Text": "ok"},
                  "/old": {"Redirect": "301:https://example.com${REQUEST_URI}"}
                }},
                "mac.tail1234.ts.net:8443": {"Handlers": null}
              },
              "AllowFunnel": {"mac.tail1234.ts.net:10000": true},
              "Services": {"svc:db": {
                "TCP": {"9999": {"HTTPS": true}},
                "Web": {"db.tail1234.ts.net:9999": {"Handlers": {"/": {"Proxy": "http://localhost:9000"}}}}
              }}
            }"#,
        );
        assert_eq!(rows(&config), []);
        assert_eq!(config.used_ports(), [443, 5432, 8443, 10000]);
    }

    #[test]
    fn a_service_without_a_scheme_is_http() {
        for (proxy, service) in [
            ("3030", "http://127.0.0.1:3030"),
            ("localhost:3030", "http://localhost:3030"),
            ("https+insecure://[::1]:3000", "https+insecure://[::1]:3000"),
            ("unix:/var/run/app.sock", "unix:/var/run/app.sock"),
        ] {
            assert_eq!(full_service(proxy), service);
        }
    }
}
