//! Whether an address asks its visitors to sign in at Cloudflare Access, judged by what it answers
//! to someone who hasn't.

use crate::services::tunnels::outside::Visit;
use tauri::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Protected,
    /// It answered, and not with a sign-in page. Says so in one sentence.
    Open(String),
    /// Nothing that tells. Says why in one sentence.
    Unknown(String),
}

/// Cloudflare's own "nothing is connected to this address" (error 1033 and its relatives).
const NOT_CONNECTED: u16 = 530;

pub fn judge(host_name: &str, visit: &Visit) -> Verdict {
    let (status, location, challenged) = match visit {
        Visit::UnknownName => {
            return Verdict::Unknown(
                "This address can't be found yet. Right after it was made, that can take a minute."
                    .to_string(),
            )
        }
        Visit::NoCertificate => {
            return Verdict::Unknown(
                "Cloudflare has no certificate for this address. For a new domain that takes a while, and a name can only be one level below the domain, such as app.example.com."
                    .to_string(),
            )
        }
        Visit::NoAnswer => {
            return Verdict::Unknown(
                "The address could not be opened. Check your internet connection.".to_string(),
            )
        }
        Visit::Answered {
            status,
            location,
            challenged,
        } => (*status, location.as_deref(), *challenged),
    };
    if (300..400).contains(&status) && location.is_some_and(|url| is_sign_in(host_name, url)) {
        return Verdict::Protected;
    }
    if challenged {
        return Verdict::Unknown(
            "Cloudflare's bot check answered first, so LocalDeck can't tell whether Access protects this address."
                .to_string(),
        );
    }
    // Access would have answered before Cloudflare looked for the tunnel.
    Verdict::Open(if status == NOT_CONNECTED {
        "Cloudflare Access doesn't protect this address yet. Cloudflare only said that nothing is connected to it."
            .to_string()
    } else {
        "The address answers without asking visitors to sign in.".to_string()
    })
}

/// `https://<team>.cloudflareaccess.com/cdn-cgi/access/login/<host name>?…`, for this name only: a
/// page may send its visitors to the sign-in page of another one.
fn is_sign_in(host_name: &str, location: &str) -> bool {
    let Ok(url) = Url::parse(location) else {
        return false;
    };
    let team = url
        .host_str()
        .and_then(|host| host.strip_suffix(".cloudflareaccess.com"));
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && team.is_some_and(|team| !team.is_empty() && !team.contains('.'))
        && url.path().strip_prefix("/cdn-cgi/access/login/") == Some(host_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answered(status: u16, location: Option<&str>) -> Visit {
        Visit::Answered {
            status,
            location: location.map(Into::into),
            challenged: false,
        }
    }

    #[test]
    fn only_the_sign_in_page_of_this_very_address_protects_it() {
        // As recorded from a real address, with other names.
        let real = "https://team.cloudflareaccess.com/cdn-cgi/access/login/app.example.com?kid=ab12&meta=eyJ0&redirect_url=%2F";
        let of = |status, location| judge("app.example.com", &answered(status, Some(location)));
        assert_eq!(of(302, real), Verdict::Protected);
        for (status, location) in [
            (200, real),
            (
                302,
                "https://team.cloudflareaccess.com/cdn-cgi/access/login/other.example.com?kid=1",
            ),
            (
                302,
                "https://team.cloudflareaccess.com/cdn-cgi/access/login/app.example.com/x",
            ),
            (302, "https://team.cloudflareaccess.com/app.example.com"),
            (
                302,
                "http://team.cloudflareaccess.com/cdn-cgi/access/login/app.example.com",
            ),
            (
                302,
                "https://cloudflareaccess.com/cdn-cgi/access/login/app.example.com",
            ),
            (
                302,
                "https://a.b.cloudflareaccess.com/cdn-cgi/access/login/app.example.com",
            ),
            (
                302,
                "https://evilcloudflareaccess.com/cdn-cgi/access/login/app.example.com",
            ),
            (
                302,
                "https://team.cloudflareaccess.com@evil.example/cdn-cgi/access/login/app.example.com",
            ),
            (
                302,
                "https://team.cloudflareaccess.com:8443/cdn-cgi/access/login/app.example.com",
            ),
            (302, "/cdn-cgi/access/login/app.example.com"),
            (302, "/login"),
            (302, ""),
        ] {
            let verdict = of(status, location);
            assert!(matches!(verdict, Verdict::Open(_)), "{location}: {verdict:?}");
        }
    }

    #[test]
    fn an_answer_without_a_sign_in_is_open_and_silence_is_not() {
        for status in [200, 302, 401, 403, 404, 502, 530] {
            let verdict = judge("app.example.com", &answered(status, None));
            assert!(matches!(verdict, Verdict::Open(_)), "{status}: {verdict:?}");
        }
        let challenged = Visit::Answered {
            status: 403,
            location: None,
            challenged: true,
        };
        for visit in [
            Visit::UnknownName,
            Visit::NoCertificate,
            Visit::NoAnswer,
            challenged,
        ] {
            let verdict = judge("app.example.com", &visit);
            assert!(
                matches!(verdict, Verdict::Unknown(_)),
                "{visit:?}: {verdict:?}"
            );
        }
    }
}
