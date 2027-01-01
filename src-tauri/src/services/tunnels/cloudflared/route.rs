//! Cloudflare's ingress rules as addresses.

use crate::models::TunnelRoute;
use crate::services::tunnels::service::local_port;

/// `None` for the catch-all rule, which has no address of its own.
pub(super) fn route(hostname: &str, path: &str, service: &str) -> Option<TunnelRoute> {
    if matches!(hostname, "" | "*") {
        return None;
    }
    Some(TunnelRoute {
        url: format!("https://{hostname}{}", plain_path(path)),
        service: service.to_string(),
        local_port: local_port(service),
    })
}

/// Paths are regular expressions; only one that is also a plain path belongs in an address.
fn plain_path(pattern: &str) -> String {
    let path = pattern.trim_start_matches('^').trim_start_matches('/');
    let plain = path
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"-_/".contains(&b));
    if path.is_empty() || !plain {
        return String::new();
    }
    format!("/{path}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_paths_become_part_of_the_address() {
        for (path, url) in [
            ("", "https://a.example.com"),
            ("/api", "https://a.example.com/api"),
            ("^/api/v1", "https://a.example.com/api/v1"),
            ("blog", "https://a.example.com/blog"),
            (r"\.(jpg|png)$", "https://a.example.com"),
        ] {
            let route = route("a.example.com", path, "http://localhost:1").unwrap();
            assert_eq!(route.url, url, "{path}");
        }
    }
}
