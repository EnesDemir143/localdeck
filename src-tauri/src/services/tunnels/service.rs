//! Reading the address of the local service behind a tunnel.

use std::net::IpAddr;

/// The port of `service` (`http://localhost:3000/app`) when it is on this machine.
pub fn local_port(service: &str) -> Option<u16> {
    let (scheme, rest) = service.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let (host, port) = match authority.rsplit_once(':') {
        // The colons of a bare IPv6 address are inside its brackets.
        Some((host, port)) if !port.ends_with(']') => (host, port.parse().ok()?),
        _ if scheme.starts_with("https") => (authority, 443),
        _ if scheme == "http" => (authority, 80),
        _ => return None,
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let local = host == "localhost"
        || host
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified());
    local.then_some(port)
}

/// Scheme, host and port of a web address, without the path.
pub fn origin(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let web = matches!(scheme, "http" | "https") && !authority.is_empty();
    web.then(|| &url[..scheme.len() + "://".len() + authority.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_services_on_this_machine_have_a_local_port() {
        for (service, port) in [
            ("http://localhost:3000", Some(3000)),
            ("http://127.0.0.1:3000/app?x=1", Some(3000)),
            ("https+insecure://[::1]:8443", Some(8443)),
            ("http://localhost", Some(80)),
            ("https://[::1]", Some(443)),
            ("ssh://localhost:22", Some(22)),
            ("ssh://localhost", None),
            ("http://192.168.1.20:80", None),
            ("https://example.com", None),
            ("http_status:404", None),
            ("unix:/var/run/app.sock", None),
        ] {
            assert_eq!(local_port(service), port, "{service}");
        }
    }

    #[test]
    fn an_origin_has_no_path() {
        assert_eq!(
            origin("http://localhost:5173/app?x#y"),
            Some("http://localhost:5173")
        );
        assert_eq!(origin("https://[::1]:3000"), Some("https://[::1]:3000"));
        assert_eq!(origin("file:///etc/passwd"), None);
        assert_eq!(origin("http:///x"), None);
    }
}
