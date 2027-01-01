//! cloudflared's own web server for its state, on loopback.

use crate::engine::http_probe::PROBE_TIMEOUT;
use crate::services::tunnels::types::CloudflaredMetrics;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Instant;

/// Far more than either answer.
const MAX_BYTES: usize = 8 << 10;

#[derive(Deserialize)]
struct QuickTunnel {
    hostname: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ready {
    ready_connections: u32,
}

/// Blocking. Asks the metrics server on loopback `port`.
pub fn metrics(port: u16) -> Option<CloudflaredMetrics> {
    let quick = get::<QuickTunnel>(port, "/quicktunnel");
    let ready = get::<Ready>(port, "/ready");
    if quick.is_none() && ready.is_none() {
        return None;
    }
    Some(CloudflaredMetrics {
        // Empty for a named tunnel.
        quick_hostname: quick.map(|q| q.hostname).filter(|host| !host.is_empty()),
        ready_connections: ready.map(|r| r.ready_connections),
    })
}

/// Whatever the status: `/ready` answers 503 while there is no connection, with the same body.
fn get<T: DeserializeOwned>(port: u16, path: &str) -> Option<T> {
    let deadline = Instant::now() + PROBE_TIMEOUT;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, PROBE_TIMEOUT).ok()?;
    stream.set_write_timeout(Some(PROBE_TIMEOUT)).ok()?;
    // HTTP/1.0: no chunks, and the end of the answer is the end of the connection.
    let request = format!("GET {path} HTTP/1.0\r\nHost: localhost:{port}\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;

    let mut answer = Vec::new();
    let mut buffer = [0; 1024];
    loop {
        // One deadline for all reads, or a server that drips would hold us for long.
        let left = deadline.checked_duration_since(Instant::now())?;
        if left.is_zero() || answer.len() > MAX_BYTES {
            return None;
        }
        stream.set_read_timeout(Some(left)).ok()?;
        match stream.read(&mut buffer).ok()? {
            0 => break,
            read => answer.extend_from_slice(&buffer[..read]),
        }
    }
    let answer = std::str::from_utf8(&answer).ok()?;
    let (head, body) = answer.split_once("\r\n\r\n")?;
    if !head.starts_with("HTTP/") {
        return None;
    }
    serde_json::from_str(body).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    /// Answers each request with what `respond` makes of its first line.
    fn serve(respond: impl Fn(&str, &mut TcpStream) + Send + 'static) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for mut stream in listener.incoming().map_while(Result::ok) {
                let mut request = [0; 512];
                let read = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..read]).into_owned();
                respond(request.lines().next().unwrap_or_default(), &mut stream);
            }
        });
        port
    }

    fn cloudflared(quick: &'static str, ready: &'static str) -> u16 {
        serve(move |request, stream| {
            let answer = if request.contains(" /quicktunnel ") {
                quick
            } else {
                ready
            };
            let _ = stream.write_all(answer.as_bytes());
        })
    }

    #[test]
    fn reads_a_connected_quick_tunnel() {
        let port = cloudflared(
            "HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\n{\"hostname\":\"tan-shut.trycloudflare.com\"}",
            "HTTP/1.0 200 OK\r\n\r\n{\"status\":200,\"readyConnections\":1,\"connectorId\":\"d6f1\"}",
        );
        assert_eq!(
            metrics(port),
            Some(CloudflaredMetrics {
                quick_hostname: Some("tan-shut.trycloudflare.com".into()),
                ready_connections: Some(1),
            })
        );
    }

    #[test]
    fn a_named_tunnel_without_a_connection_still_answers() {
        let port = cloudflared(
            "HTTP/1.0 200 OK\r\n\r\n{\"hostname\":\"\"}",
            "HTTP/1.0 503 Service Unavailable\r\n\r\n{\"status\":503,\"readyConnections\":0}",
        );
        assert_eq!(
            metrics(port),
            Some(CloudflaredMetrics {
                quick_hostname: None,
                ready_connections: Some(0),
            })
        );
    }

    #[test]
    fn other_servers_and_closed_ports_are_nothing() {
        let other = cloudflared(
            "HTTP/1.0 404 Not Found\r\n\r\nnot found",
            "HTTP/1.0 200 OK\r\n\r\n{\"ok\":true}",
        );
        assert_eq!(metrics(other), None);

        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        assert_eq!(metrics(port), None);
    }

    #[test]
    fn a_server_that_drips_or_floods_does_not_hold_us() {
        let drip = serve(|_, stream| {
            while stream.write_all(b"x").is_ok() {
                thread::sleep(Duration::from_millis(50));
            }
        });
        let flood = serve(|_, stream| while stream.write_all(&[b'x'; 4096]).is_ok() {});
        let started = Instant::now();
        assert_eq!(metrics(drip), None);
        assert_eq!(metrics(flood), None);
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
