//! The decisions behind updates, without network, clock or database.

use crate::persistence::UpdateMemory;
use tauri::Url;

const MINUTE_MS: i64 = 60 * 1000;
const CHECK_INTERVAL_MS: i64 = 24 * 60 * MINUTE_MS;
/// After a check that got no answer.
const RETRY_INTERVAL_MS: i64 = 60 * MINUTE_MS;
const MAX_NOTES: usize = 600;
const REPOSITORY: [&str; 2] = ["EnesDemir143", "localdeck"];
/// GitHub answers a download with a redirect to one of its storage hosts.
const GITHUB_HOSTS: [&str; 3] = [
    "github.com",
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];

/// Whether to look for a new version without being asked. Times are wall-clock milliseconds, so the
/// hours a computer sleeps count. One in the future means the clock was set back: it is ignored.
pub fn check_is_due(now: i64, answered_at: Option<i64>, failed_at: Option<i64>) -> bool {
    let over = |since: Option<i64>, wait: i64| {
        since.is_none_or(|since| since > now || now - since >= wait)
    };
    over(answered_at, CHECK_INTERVAL_MS) && over(failed_at, RETRY_INTERVAL_MS)
}

/// Whether a version found without being asked is worth a notification: once, and never when skipped.
pub fn should_notify(enabled: bool, version: &str, memory: &UpdateMemory) -> bool {
    let is = |known: &Option<String>| known.as_deref() == Some(version);
    enabled && !is(&memory.skipped_version) && !is(&memory.notified_version)
}

/// Releases are plain `1.2.3`. Anything else is not one of ours and must not get into a URL.
pub fn is_release_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

/// The page of a release, for installations that can't replace themselves.
pub fn release_url(version: &str) -> Option<String> {
    let [owner, name] = REPOSITORY;
    is_release_version(version)
        .then(|| format!("https://github.com/{owner}/{name}/releases/tag/v{version}"))
}

/// Where a request may be redirected to.
pub fn is_github(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url
            .host_str()
            .is_some_and(|host| GITHUB_HOSTS.contains(&host))
}

/// Whether the manifest names a file of this repository's release of `version`.
pub fn is_release_file(url: &Url, version: &str) -> bool {
    let [owner, name] = REPOSITORY;
    let tag = format!("v{version}");
    let folder = [owner, name, "releases", "download", tag.as_str()];
    let path: Vec<&str> = url.path_segments().into_iter().flatten().collect();
    is_github(url)
        && url.host_str() == Some("github.com")
        && url.username().is_empty()
        && url.password().is_none()
        && path.len() == folder.len() + 1
        && path.starts_with(&folder)
}

/// Release notes as short plain text. They are written in Markdown; its most common markers go.
pub fn plain_notes(markdown: &str) -> Option<String> {
    let mut text = String::new();
    for line in markdown.lines() {
        let line: String = line
            .replace('\t', " ")
            .replace("**", "")
            .chars()
            .filter(|c| !c.is_control() && *c != '`')
            .collect();
        let line = match line.trim_start_matches('#') {
            heading if heading.len() < line.len() && heading.starts_with(' ') => heading.trim(),
            _ => line.trim_end(),
        };
        // One empty line between paragraphs is enough, and none at the start.
        if line.is_empty() && (text.is_empty() || text.ends_with("\n\n")) {
            continue;
        }
        text.push_str(line);
        text.push('\n');
    }
    let text = text.trim_end();
    (!text.is_empty()).then(|| shorten(text))
}

/// Cut at the end of a line if that keeps at least half, otherwise at a word.
fn shorten(text: &str) -> String {
    let Some((limit, _)) = text.char_indices().nth(MAX_NOTES) else {
        return text.to_string();
    };
    let head = &text[..limit];
    let cut = head
        .rfind('\n')
        .filter(|at| *at >= limit / 2)
        .or_else(|| head.rfind(' '))
        .unwrap_or(limit);
    format!("{}…", head[..cut].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;
    const HOUR: i64 = 60 * MINUTE_MS;

    #[test]
    fn checks_once_a_day_and_retries_hourly_after_a_failure() {
        assert!(check_is_due(NOW, None, None), "never checked");
        assert!(!check_is_due(NOW, Some(NOW - 23 * HOUR), None));
        assert!(check_is_due(NOW, Some(NOW - 24 * HOUR), None));
        // The last answer is old, but GitHub could not be reached a moment ago.
        assert!(!check_is_due(NOW, None, Some(NOW - MINUTE_MS)));
        assert!(!check_is_due(
            NOW,
            Some(NOW - 48 * HOUR),
            Some(NOW - 59 * MINUTE_MS)
        ));
        assert!(check_is_due(NOW, Some(NOW - 48 * HOUR), Some(NOW - HOUR)));
        assert!(
            !check_is_due(NOW, Some(NOW - 2 * HOUR), Some(NOW - HOUR)),
            "a failed check by hand doesn't bring the daily one forward"
        );
    }

    #[test]
    fn a_clock_that_was_set_back_does_not_stop_the_checks() {
        assert!(check_is_due(NOW, Some(NOW + 900 * HOUR), None));
        assert!(check_is_due(NOW, None, Some(NOW + 900 * HOUR)));
    }

    #[test]
    fn notifies_once_per_version_unless_it_is_skipped_or_turned_off() {
        let fresh = UpdateMemory::default();
        assert!(should_notify(true, "0.4.1", &fresh));
        assert!(!should_notify(false, "0.4.1", &fresh));
        let notified = UpdateMemory {
            notified_version: Some("0.4.1".into()),
            ..fresh.clone()
        };
        assert!(!should_notify(true, "0.4.1", &notified));
        assert!(should_notify(true, "0.4.2", &notified));
        let skipped = UpdateMemory {
            skipped_version: Some("0.4.1".into()),
            ..fresh
        };
        assert!(!should_notify(true, "0.4.1", &skipped));
        assert!(should_notify(true, "0.4.2", &skipped));
    }

    #[test]
    fn only_plain_versions_get_a_release_page() {
        assert_eq!(
            release_url("0.4.10").as_deref(),
            Some("https://github.com/EnesDemir143/localdeck/releases/tag/v0.4.10")
        );
        for version in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1..3",
            "v1.2.3",
            "1.2.3-beta",
            "1.2.3+1",
            "1.2.3/../..",
            "1.2.3 ",
            "1.2.٣",
        ] {
            assert_eq!(release_url(version), None, "{version:?}");
        }
    }

    #[test]
    fn redirects_stay_on_github_over_https() {
        let allowed = |url: &str| is_github(&url.parse().unwrap());
        assert!(allowed("https://github.com/a/b"));
        assert!(allowed(
            "https://release-assets.githubusercontent.com/x?sig=1"
        ));
        assert!(allowed("https://objects.githubusercontent.com/x"));
        for url in [
            "http://github.com/a/b",
            "https://github.com:8443/a/b",
            "https://github.com.evil.example/a",
            "https://evil.example/github.com",
            "https://raw.githubusercontent.com/a/b",
            "https://github.com@evil.example/a",
            "file:///etc/passwd",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }

    #[test]
    fn packages_come_from_the_release_of_their_own_version() {
        let allowed = |url: &str| is_release_file(&url.parse().unwrap(), "0.4.1");
        let base = "https://github.com/EnesDemir143/localdeck/releases/download";
        assert!(allowed(&format!("{base}/v0.4.1/LocalDeck.app.tar.gz")));
        for url in [
            format!("{base}/v0.4.0/LocalDeck.app.tar.gz"),
            format!("{base}/v0.4.1/../v0.4.0/LocalDeck.app.tar.gz"),
            format!("{base}/v0.4.1/a/b"),
            format!("{base}/v0.4.1"),
            "https://github.com/someone/localdeck/releases/download/v0.4.1/a".into(),
            "http://github.com/EnesDemir143/localdeck/releases/download/v0.4.1/a".into(),
            "https://user:pw@github.com/EnesDemir143/localdeck/releases/download/v0.4.1/a".into(),
            "https://objects.githubusercontent.com/EnesDemir143/localdeck/releases/download/v0.4.1/a"
                .into(),
        ] {
            assert!(!allowed(&url), "{url}");
        }
    }

    #[test]
    fn notes_lose_markdown_and_control_characters() {
        let notes = "\n### What is new\r\n\r\n\r\n- **Remotes:** run `ssh`\u{1b}[31m\u{0}\n#hashtag stays\n\tindented\n";
        assert_eq!(
            plain_notes(notes).unwrap(),
            "What is new\n\n- Remotes: run ssh[31m\n#hashtag stays\n indented"
        );
        assert_eq!(plain_notes(" \n###  \n``\n"), None);
    }

    #[test]
    fn long_notes_end_at_a_line_or_a_word() {
        let lines = "- twenty characters\n".repeat(50);
        let notes = plain_notes(&lines).unwrap();
        assert!(notes.ends_with("- twenty characters…"), "{notes}");
        assert!(notes.chars().count() <= MAX_NOTES + 1);

        let words = plain_notes(&"çok uzun ".repeat(100)).unwrap();
        assert!(
            words.ends_with("çok…") || words.ends_with("uzun…"),
            "{words}"
        );
        assert!(words.chars().count() <= MAX_NOTES + 1);

        let unbroken = plain_notes(&"ü".repeat(2_000)).unwrap();
        assert_eq!(unbroken.chars().count(), MAX_NOTES + 1);
    }
}
