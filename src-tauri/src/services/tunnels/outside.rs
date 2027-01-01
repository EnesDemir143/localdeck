//! What tunnels need from the world beyond the two tools: the user's browser, a visit to an address
//! they made, and time. Replaced in tests.

use crate::error::AppResult;
use crate::platform;
use reqwest::redirect::Policy;
use reqwest::{header, Client};
use std::error::Error;
use std::time::Duration;

const VISIT_TIMEOUT: Duration = Duration::from_secs(10);

/// What an address says to someone who isn't signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Visit {
    Answered {
        status: u16,
        /// Where it sends its visitors; not followed.
        location: Option<String>,
        /// Cloudflare wants to see first whether this is a person.
        challenged: bool,
    },
    /// Not in DNS, as far as this machine knows.
    UnknownName,
    /// There is no secure connection under this name.
    NoCertificate,
    NoAnswer,
}

type OpenUrl = dyn Fn(&str) -> AppResult<()> + Send + Sync;

pub struct Outside {
    pub open_url: Box<OpenUrl>,
    /// Visits `https://<host name>/`. Blocks.
    pub visit: Box<dyn Fn(&str) -> Visit + Send + Sync>,
    /// How long a new DNS record gets before it is asked for: whoever asks too early is told for
    /// minutes that there is none.
    pub dns_delay: Duration,
    /// How often a protected address is checked while it is shared.
    pub check_every: Duration,
    pub sign_in_within: Duration,
}

impl Default for Outside {
    fn default() -> Self {
        Self {
            open_url: Box::new(platform::open_url),
            visit: Box::new(|host_name| tauri::async_runtime::block_on(visit(host_name))),
            dns_delay: Duration::from_secs(5),
            check_every: Duration::from_secs(5 * 60),
            sign_in_within: Duration::from_secs(10 * 60),
        }
    }
}

async fn visit(host_name: &str) -> Visit {
    // The one the updater sets too, whoever is first. It is deprecated for lacking post-quantum
    // algorithms; a visit carries nothing that has to stay secret.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(VISIT_TIMEOUT)
        .user_agent("LocalDeck")
        .https_only(true)
        .build();
    let client = match client {
        Ok(client) => client,
        Err(err) => {
            tracing::warn!(%err, "could not prepare a visit");
            return Visit::NoAnswer;
        }
    };
    match client.get(format!("https://{host_name}/")).send().await {
        // The body is never read.
        Ok(answer) => {
            let header = |name| answer.headers().get(name).and_then(|v| v.to_str().ok());
            Visit::Answered {
                status: answer.status().as_u16(),
                location: header(header::LOCATION.as_str()).map(str::to_string),
                challenged: header("cf-mitigated") == Some("challenge"),
            }
        }
        Err(err) => failure(&err),
    }
}

/// `reqwest` tells these apart only in the texts of the errors behind its own.
fn failure(err: &reqwest::Error) -> Visit {
    if err.is_timeout() {
        return Visit::NoAnswer;
    }
    let mut next = err.source();
    while let Some(cause) = next {
        let text = cause.to_string().to_lowercase();
        if text.contains("dns error") {
            return Visit::UnknownName;
        }
        if text.contains("certificate") || text.contains("alert") {
            return Visit::NoCertificate;
        }
        next = cause.source();
    }
    Visit::NoAnswer
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand: `cargo test --lib visits_real -- --ignored`.
    #[test]
    #[ignore = "needs the internet"]
    fn visits_real_addresses() {
        let visit = Outside::default().visit;
        assert!(matches!(
            visit("example.com"),
            Visit::Answered { status: 200, .. }
        ));
        assert_eq!(visit("localdeck-test.invalid"), Visit::UnknownName);
        assert_eq!(visit("wrong.host.badssl.com"), Visit::NoCertificate);
    }
}
