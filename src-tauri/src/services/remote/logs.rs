//! The end of the logs of a remote's projects, containers and units.
//!
//! Units are read as JSON, which `journalctl` prints one entry per line with its exact time. The
//! short formats would do for people, but there a message with a line break looks like two entries
//! and one that isn't UTF-8 is replaced by its size.
//!
//! Every start of a project by LocalDeck is a run of its own, and the journal keeps the earlier
//! ones. Only the newest run is shown, as `more` tells; for a project that is stopped, its last one.

use super::access::{Actor, Permission};
use super::probe::clean;
use super::script::{Host, Sections};
use super::units::unit_prefix;
use crate::error::{AppError, AppResult};
use crate::models::{
    Availability, ContainerInfo, ControlTarget, RemoteId, RemoteSnapshot, ServiceLog,
    ServiceLogLine, ServiceUnit, UnitScope,
};
use crate::services::runtime::{lock, Runtime};
use crate::services::tunnels::log::{plain_text, redact, MAX_CHARS};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

const MAX_LINES: usize = 500;
const MAX_BYTES: usize = 256 * 1024;
/// Logs of one project that are read at once.
const MAX_PARTS: usize = 16;
/// What the server sends, for one log and for all. A journal entry takes about 500 bytes around its
/// message, and the answer to a call must stay below 4 MB.
const PART_BYTES: usize = 1 << 20;
const ALL_BYTES: usize = 3 << 20;
/// Longer than all logs together may take on the server.
const TIMEOUT: Duration = Duration::from_secs(75);

/// Input: seconds and bytes for each log, lines for each log, and then kind and name of each.
///
/// What a tool prints is cut from the beginning, so `whole` is only there if nothing was cut.
/// Podman needs seconds for its own journal entries, which `journalctl` finds at once.
/// As JSON, `journalctl` doesn't say that it may not read something, so it is asked once more.
const SCRIPT: &str = r#"IFS= read -r seconds; IFS= read -r bytes; IFS= read -r lines
limit=
command -v timeout >/dev/null && limit="timeout $seconds"
n=0
while IFS= read -r kind && IFS= read -r name; do
  n=$((n + 1)) form=journal
  case "$kind" in
    user) set -- --user-unit="$name" ;;
    system) set -- --unit="$name" ;;
    podman)
      driver=$($limit podman container inspect --format "{{.HostConfig.LogConfig.Type}}" "$name" </dev/null 2>/dev/null)
      if [ "$driver" = journald ] && command -v journalctl >/dev/null; then
        set -- CONTAINER_ID_FULL="$name"
      else
        form=podman
      fi ;;
    docker) form=docker ;;
    *) continue ;;
  esac
  echo "$mark form-$n $form"
  echo "$mark log-$n"
  {
    echo "$mark whole-$n"
    if [ "$form" = journal ]; then
      $limit journalctl -q -a --no-pager -o json --output-fields=MESSAGE,_SYSTEMD_INVOCATION_ID,INVOCATION_ID,USER_INVOCATION_ID -n "$lines" "$@"
    else
      $limit "$form" logs --timestamps --tail "$lines" "$name"
    fi </dev/null 2>&1
    status=$?
    echo; echo "$mark exit-$n $status"
  } | tail -c "$bytes"
  echo "$mark hint-$n"
  case "$kind" in
    user) $limit journalctl --user -n 1 --no-pager </dev/null 2>&1 >/dev/null | head -c 1000 ;;
    system) $limit journalctl -n 1 --no-pager </dev/null 2>&1 >/dev/null | head -c 1000 ;;
  esac
  echo
done"#;

/// One log on the server.
#[derive(Debug, PartialEq, Eq)]
struct Part {
    /// As the script calls it.
    kind: &'static str,
    /// A checked container id or unit name, or LocalDeck's own pattern for the units of a project.
    name: String,
    /// Without the runs before.
    newest_run: bool,
}

/// A log and what it is called, or why it can't be read.
type Named = (String, AppResult<Part>);

#[derive(Debug, PartialEq, Eq)]
struct Line {
    /// Epoch microseconds.
    at: Option<i64>,
    text: String,
}

fn refused(logs: &Availability) -> AppError {
    let reason = logs.reason.clone();
    let message = reason.unwrap_or_else(|| "This log can't be read".into());
    match &logs.fix_command {
        None => AppError::Unsupported(message),
        fix => AppError::RemoteUnavailable {
            message,
            fix_command: fix.clone(),
        },
    }
}

fn gone(what: &str) -> AppError {
    AppError::InvalidInput(format!(
        "This {what} is no longer there. Refresh the server."
    ))
}

fn container_part(container: &ContainerInfo) -> AppResult<Part> {
    if !container.controls.logs.available {
        return Err(refused(&container.controls.logs));
    }
    let (kind, id) = match container.id.split_once(':') {
        Some(("docker", id)) => ("docker", id),
        Some(("podman", id)) => ("podman", id),
        _ => ("", ""),
    };
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AppError::Unsupported(
            "The server gave this container an id that LocalDeck doesn't understand".into(),
        ));
    }
    Ok(Part {
        kind,
        name: id.into(),
        newest_run: false,
    })
}

/// `journalctl` takes `*`, `?` and `[` for patterns, which systemd allows in no name.
fn is_unit_name(name: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_alphanumeric() || b":-_.\\@".contains(&b);
    name.len() <= 255
        && name.ends_with(".service")
        && !name.starts_with(['-', '.'])
        && name.bytes().all(allowed)
}

fn unit_part(unit: &ServiceUnit) -> AppResult<Part> {
    if !unit.controls.logs.available {
        return Err(refused(&unit.controls.logs));
    }
    if !is_unit_name(&unit.name) {
        return Err(AppError::Unsupported(
            "The server gave this service a name that systemd doesn't allow".into(),
        ));
    }
    Ok(Part {
        kind: match unit.scope {
            UnitScope::User => "user",
            UnitScope::System => "system",
        },
        name: unit.name.clone(),
        newest_run: unit.managed,
    })
}

/// The logs that belong to `target`. Those of a project that can't be read are named as well.
fn parts(snapshot: &RemoteSnapshot, target: &ControlTarget) -> AppResult<Vec<Named>> {
    let projects = &snapshot.projects;
    match target {
        ControlTarget::Container(id) => {
            let mut all = projects.iter().flat_map(|project| &project.containers);
            let container = all.find(|container| container.id == *id);
            let container = container.ok_or_else(|| gone("container"))?;
            Ok(vec![(String::new(), container_part(container))])
        }
        ControlTarget::Unit(id) => {
            let of_projects = projects.iter().flat_map(|project| &project.units);
            let unit = snapshot.units.iter().chain(of_projects);
            let unit = unit.into_iter().find(|unit| unit.id == *id);
            let unit = unit.ok_or_else(|| gone("service"))?;
            Ok(vec![(String::new(), unit_part(unit))])
        }
        ControlTarget::Project(id) => {
            let project = projects.iter().find(|project| project.id == *id);
            let project = project.ok_or_else(|| gone("project"))?;
            if !project.controls.logs.available {
                return Err(refused(&project.controls.logs));
            }
            let containers = project.containers.iter();
            let containers = containers.map(|c| (c.name.clone(), container_part(c)));
            let units = project.units.iter().map(|unit| {
                // Its name is a hash, which tells the user nothing.
                let name = if unit.managed { "Command" } else { &unit.name };
                (name.to_string(), unit_part(unit))
            });
            let mut parts: Vec<Named> = containers.chain(units).collect();
            if parts.is_empty() {
                // systemd forgets a unit that has ended, the journal doesn't.
                let part = Part {
                    kind: "user",
                    name: format!("{}*", unit_prefix(id)),
                    newest_run: true,
                };
                parts.push((String::new(), Ok(part)));
            }
            for (_, part) in parts.iter_mut().skip(MAX_PARTS) {
                *part = Err(AppError::Unsupported(format!(
                    "Not read, because LocalDeck reads {MAX_PARTS} logs of a project at once"
                )));
            }
            Ok(parts)
        }
    }
}

/// `text` as a number if it is `length` digits.
fn digits(text: &str, length: usize) -> Option<i64> {
    let plain = text.len() == length && text.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| text.parse().ok()).flatten()
}

/// Epoch microseconds of `2027-01-01T17:03:41.369383000+03:00`, as both engines print it.
fn time(text: &str) -> Option<i64> {
    let (date, rest) = text.split_once('T')?;
    let (year, date) = date.split_once('-')?;
    let (month, day) = date.split_once('-')?;
    let (year, month, day) = (digits(year, 4)?, digits(month, 2)?, digits(day, 2)?);
    let (clock, zone) = rest.split_at(rest.find(['Z', '+', '-'])?);
    let minutes = |text: &str| {
        let (hours, minutes) = text.split_once(':')?;
        Some(digits(hours, 2)? * 60 + digits(minutes, 2)?)
    };
    let offset = match zone.split_at(1) {
        ("Z", "") => 0,
        ("+", east) => minutes(east)?,
        ("-", west) => -minutes(west)?,
        _ => return None,
    };
    let (clock, fraction) = clock.split_once('.').unwrap_or((clock, "0"));
    let (clock, seconds) = clock.rsplit_once(':')?;
    let seconds = (minutes(clock)? - offset) * 60 + digits(seconds, 2)?;
    if year == 0 || !(1..=12).contains(&month) || !(1..=31).contains(&day) || fraction.len() > 9 {
        return None;
    }
    let micros = digits(fraction, fraction.len())? * 1_000_000 / 10_i64.pow(fraction.len() as u32);
    // Years that begin in March have their leap day at the end.
    let (year, month) = match month {
        1 | 2 => (year - 1, month + 9),
        _ => (year, month - 3),
    };
    let days = year * 365 + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day;
    Some(((days - 719_469) * 86_400 + seconds) * 1_000_000 + micros)
}

/// `2027-01-01T17:03:41.369383000Z message`. What has no time comes from the engine itself.
fn engine_line(line: &str) -> Line {
    let (first, rest) = line.split_once(' ').unwrap_or((line, ""));
    match time(first) {
        Some(at) => Line {
            at: Some(at),
            text: rest.into(),
        },
        None => Line {
            at: None,
            text: line.into(),
        },
    }
}

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "__REALTIME_TIMESTAMP", default)]
    at: Value,
    #[serde(rename = "MESSAGE", default)]
    message: Value,
    /// Of what the unit itself printed.
    #[serde(rename = "_SYSTEMD_INVOCATION_ID", default)]
    own_run: Value,
    /// Of what systemd said about it.
    #[serde(rename = "INVOCATION_ID", default)]
    system_run: Value,
    #[serde(rename = "USER_INVOCATION_ID", default)]
    user_run: Value,
}

impl Entry {
    fn run(&self) -> Option<&str> {
        // Said about a unit, it is also what systemd itself runs as. So that one comes last.
        let runs = [&self.user_run, &self.system_run, &self.own_run];
        runs.into_iter().find_map(Value::as_str)
    }
}

/// A field that isn't plain text is a list of its bytes, and one that is there twice a list of both.
fn message(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(list) => {
            let bytes: Option<Vec<u8>> = list
                .iter()
                .map(|byte| byte.as_u64().and_then(|byte| u8::try_from(byte).ok()))
                .collect();
            match bytes {
                Some(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                None => {
                    let texts = list.iter().filter_map(Value::as_str);
                    texts.collect::<Vec<_>>().join("\n")
                }
            }
        }
        _ => "[This message can't be shown]".into(),
    }
}

/// Lines, and whether earlier runs were left out.
fn journal(lines: &[String], newest_run: bool) -> (Vec<Line>, bool) {
    let entries = lines
        .iter()
        .filter_map(|line| serde_json::from_str(line).ok());
    let mut entries: Vec<Entry> = entries.collect();
    let before = entries.len();
    if let Some(run) = entries.iter().rev().find_map(Entry::run) {
        if newest_run {
            let run = run.to_string();
            let first = entries.iter().position(|entry| entry.run() == Some(&run));
            entries.drain(..first.unwrap_or(0));
            entries.retain(|entry| entry.run().is_none_or(|of| of == run));
        }
    }
    let left_out = entries.len() < before;
    let lines = entries.iter().flat_map(|entry| {
        let at = entry.at.as_str().and_then(|at| at.parse().ok());
        let text = message(&entry.message);
        let lines = text.trim_end_matches('\n').split('\n');
        let lines = lines.map(|text| Line {
            at,
            text: text.into(),
        });
        lines.collect::<Vec<_>>()
    });
    (lines.collect(), left_out)
}

fn journal_denied() -> AppError {
    AppError::RemoteUnavailable {
        message: "This account may not read this log in the server's journal.".into(),
        fix_command: Some("sudo usermod -aG systemd-journal \"$USER\"".into()),
    }
}

/// Why there is no log, from what the tool said last.
fn problem(said: &[String], exit: Option<&str>, form: &str) -> AppError {
    let tool = match form {
        "docker" => "Docker",
        "podman" => "Podman",
        _ => "The journal",
    };
    if exit == Some("124") {
        return AppError::ToolUnavailable(format!("{tool} didn't answer in time"));
    }
    let last = said.iter().rev().find(|line| !line.trim().is_empty());
    let last = clean(&redact(&plain_text(last.map_or("", String::as_str))));
    let lower = last.to_ascii_lowercase();
    let has = |part: &str| lower.contains(part);
    if form == "journal" && (has("permission") || has("no journal files")) {
        journal_denied()
    } else if has("permission denied") {
        AppError::Unsupported(format!("This account may not use {tool}"))
    } else if has("no such container") || has("no container with") {
        gone("container")
    } else if last.is_empty() {
        AppError::ToolUnavailable(format!("{tool} gave no log"))
    } else {
        AppError::ToolUnavailable(format!("{tool} gave no log: {last}"))
    }
}

/// The lines of the log with this number, and whether there are more.
fn read(
    sections: &Sections,
    number: usize,
    part: &Part,
    wanted: usize,
) -> AppResult<(Vec<Line>, bool)> {
    let of = |name: &str| format!("{name}-{number}");
    let form = sections.first(&of("form")).unwrap_or_default();
    let cut = !sections.has(&of("whole"));
    let said = match cut {
        // The first line may have lost its beginning.
        true => sections.lines(&of("log")).get(1..).unwrap_or_default(),
        false => sections.lines(&of("whole")),
    };
    let exit = sections.first(&of("exit"));
    if exit != Some("0") {
        return Err(problem(said, exit, form));
    }
    let (lines, left_out) = if form == "journal" {
        journal(said, part.newest_run)
    } else {
        // The script ends the last line, which has mostly ended already.
        let said = said.strip_suffix(&[String::new()]).unwrap_or(said);
        (said.iter().map(|line| engine_line(line)).collect(), false)
    };
    if lines.is_empty() {
        let hint = sections.lines(&of("hint")).join(" ").to_ascii_lowercase();
        let unreadable = ["not seeing messages", "permission", "no journal files"];
        if unreadable.iter().any(|sign| hint.contains(sign)) {
            return Err(journal_denied());
        }
    }
    let more = cut || left_out || lines.len() > wanted;
    Ok((lines, more))
}

/// One log out of several, oldest first, each line with the number of its log. What has no time
/// stays behind the line before it.
fn merge(logs: Vec<(usize, Vec<Line>)>) -> Vec<(usize, Line)> {
    let mut all = Vec::new();
    for (log, lines) in logs {
        let mut at = lines.iter().find_map(|line| line.at).unwrap_or(i64::MIN);
        for line in lines {
            at = line.at.unwrap_or(at);
            all.push((at, log, line));
        }
    }
    // Also within one log: an engine reads the two outputs of a container side by side.
    all.sort_by_key(|(at, ..)| *at);
    all.into_iter().map(|(_, log, line)| (log, line)).collect()
}

/// The end of `lines` within the limits, cleaned, and whether something was cut. `names` are those
/// of the logs, if there are several.
fn bounded(
    lines: Vec<(usize, Line)>,
    names: Option<&[String]>,
    count: usize,
) -> (Vec<ServiceLogLine>, bool) {
    let all = lines.len();
    let mut left = MAX_BYTES;
    let mut kept: Vec<ServiceLogLine> = lines
        .into_iter()
        .rev()
        .take(count)
        .map(|(log, line)| ServiceLogLine {
            at: line.at.map(|at| at.div_euclid(1_000)),
            source: names.map(|names| names[log].clone()),
            text: clean_line(&line.text),
        })
        .take_while(|line| {
            let size = line.text.len() + line.source.as_ref().map_or(0, String::len);
            let fits = size <= left;
            left = left.saturating_sub(size);
            fits
        })
        .collect();
    kept.reverse();
    let cut = kept.len() < all;
    (kept, cut)
}

fn clean_line(text: &str) -> String {
    // Nothing beyond this is shown, and a line of a megabyte would take long.
    let end = text.char_indices().nth(MAX_CHARS * 8);
    let text = &text[..end.map_or(text.len(), |(end, _)| end)];
    redact(&plain_text(text)).chars().take(MAX_CHARS).collect()
}

impl Runtime {
    /// Reads the end of what `target` said. What may not be read is an error, never an empty log;
    /// of a project, a line says so as long as some other part of it can be read.
    pub fn read_remote_log(
        &self,
        actor: Actor,
        id: RemoteId,
        target: &ControlTarget,
        lines: usize,
    ) -> AppResult<ServiceLog> {
        let remote = self.allow_on_remote(actor, id, Permission::ReadLogs)?;
        let known = lock(&self.remotes.visit(id).state).snapshot.clone();
        let parts = match known {
            Some(snapshot) => parts(&snapshot, target)?,
            None => {
                let snapshot = self.refresh_remote(id)?;
                self.allow_on_remote(actor, id, Permission::ReadLogs)?;
                parts(&snapshot, target)?
            }
        };
        self.service_log(Host::Remote(&remote), parts, lines)
    }

    /// The end of what a unit of this machine said.
    pub(crate) fn log_of_unit_here(
        &self,
        unit: &ServiceUnit,
        lines: usize,
    ) -> AppResult<ServiceLog> {
        let part = unit_part(unit);
        self.service_log(Host::Here, vec![(String::new(), part)], lines)
    }

    /// The end of what a container of this machine said.
    pub(crate) fn log_of_container_here(
        &self,
        container: &ContainerInfo,
        lines: usize,
    ) -> AppResult<ServiceLog> {
        let part = container_part(container);
        self.service_log(Host::Here, vec![(String::new(), part)], lines)
    }

    fn service_log(&self, host: Host, parts: Vec<Named>, lines: usize) -> AppResult<ServiceLog> {
        let lines = lines.clamp(1, MAX_LINES);
        let readable: Vec<&Part> = parts.iter().filter_map(|(_, p)| p.as_ref().ok()).collect();
        let sections = if readable.is_empty() {
            Sections::default()
        } else {
            let seconds = (60 / readable.len()).clamp(4, 15).to_string();
            let bytes = (ALL_BYTES / readable.len()).min(PART_BYTES).to_string();
            // One more than wanted, to know whether there is more.
            let count = (lines + 1).to_string();
            let mut input = vec![seconds.as_str(), &bytes, &count];
            input.extend(readable.iter().flat_map(|part| [part.kind, &part.name]));
            self.ask_host(host, SCRIPT, &input, TIMEOUT)?
        };

        let (names, parts): (Vec<String>, Vec<AppResult<Part>>) = parts.into_iter().unzip();
        let names = (names.len() > 1).then_some(names.as_slice());
        let (mut logs, mut problems, mut more, mut number) = (Vec::new(), Vec::new(), false, 0);
        for (log, part) in parts.into_iter().enumerate() {
            let answer = part.and_then(|part| {
                number += 1;
                read(&sections, number, &part, lines)
            });
            match answer {
                Ok((lines, has_more)) => {
                    more |= has_more;
                    logs.push((log, lines));
                }
                Err(err) => problems.push((log, err)),
            }
        }
        if logs.is_empty() {
            let first = problems.into_iter().next();
            return Err(first.map_or_else(|| gone("project"), |(_, err)| err));
        }
        let room = lines.saturating_sub(problems.len());
        let (mut lines, cut) = bounded(merge(logs), names, room);
        lines.extend(problems.into_iter().map(|(log, err)| ServiceLogLine {
            at: None,
            source: names.map(|names| names[log].clone()),
            text: format!("[LocalDeck couldn't read this log: {err}]"),
        }));
        Ok(ServiceLog {
            lines,
            more: more || cut,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::project_detector::DetectorConfig;
    use crate::engine::Engine;
    use crate::models::{
        AgentAccess, ContainerEngine, ContainerState, Controls, HostCapabilities,
        RemoteAgentAccess, RemoteProject, RuntimeStatus, Settings, TunnelTool, UnitState,
    };
    use crate::persistence::Database;
    use crate::services::remote::SshPaths;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;

    const WEB: &str = "446e43f87bc64c347893824cdc3803412117183fd5c79fb3b0ba75586a57bdbc";
    const DB: &str = "9931a2595dd37c347893824cdc3803412117183fd5c79fb3b0ba75586a57bdbc";

    /// Recorded with `journalctl -o json` of systemd 257: two runs of a unit that LocalDeck started.
    const JOURNAL: &str = r#"{"MESSAGE":"first run","__REALTIME_TIMESTAMP":"1798822226100000","_SYSTEMD_INVOCATION_ID":"aaa"}
{"SYSLOG_IDENTIFIER":"systemd","USER_INVOCATION_ID":"fff","__REALTIME_TIMESTAMP":"1798822226132658","MESSAGE":"Started web.service.","__MONOTONIC_TIMESTAMP":"843513749531"}
{"MESSAGE":[99,97,102,195,169,32,27,91,51,49,109,114,101,100,27,91,48,109],"__REALTIME_TIMESTAMP":"1798822226168981","_SYSTEMD_INVOCATION_ID":"fff"}
{"MESSAGE":[98,97,100,32,255],"__REALTIME_TIMESTAMP":"1798822226168981","_SYSTEMD_INVOCATION_ID":"fff"}
{"MESSAGE":"password=hunter2\n\tat line 2","__REALTIME_TIMESTAMP":"1798822226168981","_SYSTEMD_INVOCATION_ID":"fff"}
{"MESSAGE":null,"__REALTIME_TIMESTAMP":"1798822226169450"}
"#;

    /// Stands in for all three tools. What it prints is in a file named after it and its target.
    const TOOL: &str = r#"#!/bin/sh
here=$(dirname "$0")
tool=$(basename "$0")
echo "$tool $*" >>"$here/calls"
case "$*" in
*inspect*) cat "$here/driver" 2>/dev/null; exit ;;
"--user -n 1 --no-pager" | "-n 1 --no-pager") cat "$here/hint" >&2 2>/dev/null; exit ;;
esac
for target; do case "$target" in *=*) name=${target#*=} ;; *) name=$target ;; esac; done
cat "$here/$name.out" || exit 1
[ ! -e "$here/$name.err" ] || { cat "$here/$name.err" >&2; exit 125; }
"#;

    /// Runs the real script here, as a server's login shell would, with the tools above.
    const SSH: &str = r#"#!/bin/sh
here=$(dirname "$0")
case "$*" in
*" -oControlMaster=yes "*)
	for arg; do case "$arg" in -oControlPath=*) socket=${arg#*=} ;; esac; done
	: >"$socket"; exit ;;
esac
for last; do :; done
PATH="$here:$PATH" exec sh -c "$last"
"#;

    struct Harness {
        runtime: Runtime,
        id: RemoteId,
        tmp: tempfile::TempDir,
    }

    fn harness(snapshot: RemoteSnapshot) -> Harness {
        let tmp = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("ssh", SSH),
            ("journalctl", TOOL),
            ("docker", TOOL),
            ("podman", TOOL),
        ] {
            let path = tmp.path().join(name);
            fs::write(&path, text).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut db = Database::open_in_memory().unwrap();
        let id = db.insert_remote("box", "box", "m", 1).unwrap().unwrap().id;
        let runtime = Runtime::new(db, Engine::new(DetectorConfig::default())).unwrap();
        runtime.set_ssh_paths(SshPaths {
            ssh: Some(tmp.path().join("ssh")),
            config: None,
        });
        lock(&runtime.remotes.visit(id).state).snapshot = Some(Arc::new(snapshot));
        Harness { runtime, id, tmp }
    }

    impl Harness {
        fn file(&self, name: &str, text: &str) {
            fs::write(self.tmp.path().join(name), text).unwrap();
        }

        fn calls(&self) -> String {
            fs::read_to_string(self.tmp.path().join("calls")).unwrap_or_default()
        }

        fn read(&self, target: ControlTarget, lines: usize) -> AppResult<ServiceLog> {
            self.runtime
                .read_remote_log(Actor::User, self.id, &target, lines)
        }
    }

    fn controls(logs: Availability) -> Controls {
        Controls {
            logs,
            ..Controls::default()
        }
    }

    fn container(engine: &str, id: &str, name: &str) -> ContainerInfo {
        ContainerInfo {
            id: format!("{engine}:{id}"),
            engine: ContainerEngine::Docker,
            name: name.into(),
            image: String::new(),
            state: ContainerState::Running,
            status: String::new(),
            ports: Vec::new(),
            cpu_percent: None,
            memory_bytes: None,
            controls: controls(Availability::yes()),
        }
    }

    fn unit(scope: UnitScope, name: &str, managed: bool) -> ServiceUnit {
        ServiceUnit {
            id: format!("unit:{name}"),
            scope,
            name: name.into(),
            description: String::new(),
            state: UnitState::Running,
            status: String::new(),
            managed,
            project_id: None,
            cpu_percent: None,
            memory_bytes: None,
            controls: controls(Availability::yes()),
        }
    }

    fn snapshot(containers: Vec<ContainerInfo>, units: Vec<ServiceUnit>) -> RemoteSnapshot {
        let project = RemoteProject {
            id: "dir:/srv/web".into(),
            name: "Web".into(),
            detected_name: "Web".into(),
            favorite: false,
            root_path: None,
            status: RuntimeStatus::Running,
            ports: Vec::new(),
            url: None,
            processes: Vec::new(),
            containers,
            units,
            memory_bytes: 0,
            cpu_percent: None,
            controls: controls(Availability::yes()),
            primary_command: None,
            launch_profiles: Vec::new(),
        };
        RemoteSnapshot {
            remote_id: 1,
            host_name: "box".into(),
            capabilities: HostCapabilities::default(),
            projects: vec![project],
            units: Vec::new(),
            ports: Vec::new(),
            addresses: Vec::new(),
            tunnels: Vec::new(),
            cloudflared: TunnelTool::default(),
            tailscale: TunnelTool::default(),
            notes: Vec::new(),
            checked_at: 1,
        }
    }

    fn project() -> ControlTarget {
        ControlTarget::Project("dir:/srv/web".into())
    }

    fn of_unit(name: &str) -> ControlTarget {
        ControlTarget::Unit(format!("unit:{name}"))
    }

    fn of_container(engine: &str, id: &str) -> ControlTarget {
        ControlTarget::Container(format!("{engine}:{id}"))
    }

    fn texts(log: &ServiceLog) -> Vec<&str> {
        log.lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn times_of_both_engines_are_read_and_nonsense_is_not() {
        for (text, expected) in [
            ("1970-01-01T00:00:00Z", Some(0)),
            ("2000-02-29T12:00:00.5Z", Some(951_825_600_500_000)),
            (
                "2027-01-01T19:50:26.168981000+03:00",
                Some(1_798_822_226_168_981),
            ),
            (
                "2026-12-31T22:20:26.168981-05:30",
                Some(1_798_775_426_168_981),
            ),
            ("2027-13-01T00:00:00Z", None),
            ("2027-01-01T00:00:00", None),
            ("2027-01-01T00:00:00.Z9", None),
            ("2027-01-01T00:00:00.1234567890Z", None),
            ("2027-01-01T+1:00:00Z", None),
            ("é027-01-01T00:00:00Z", None),
            ("TZ", None),
        ] {
            assert_eq!(time(text), expected, "{text}");
        }
    }

    #[test]
    fn journal_entries_become_clean_lines_with_their_time() {
        let h = harness(snapshot(
            vec![],
            vec![unit(UnitScope::User, "web.service", false)],
        ));
        h.file("web.service.out", JOURNAL);
        let log = h.read(of_unit("web.service"), 100).unwrap();
        assert_eq!(
            texts(&log),
            [
                "first run",
                "Started web.service.",
                "café red",
                "bad \u{fffd}",
                "password=[redacted]",
                " at line 2",
                "[This message can't be shown]",
            ]
        );
        assert_eq!(log.lines[2].at, Some(1_798_822_226_168));
        assert!(!log.more && log.lines[0].source.is_none());
        assert!(h.calls().contains("--user-unit=web.service"));
    }

    #[test]
    fn of_a_unit_localdeck_started_only_the_newest_run_is_shown() {
        let h = harness(snapshot(
            vec![],
            vec![unit(UnitScope::User, "web.service", true)],
        ));
        h.file("web.service.out", JOURNAL);
        let log = h.read(project(), 100).unwrap();
        assert_eq!(texts(&log)[0], "Started web.service.");
        assert!(log.more, "the earlier run is not shown");
    }

    #[test]
    fn a_stopped_project_shows_its_last_run_although_systemd_forgot_the_unit() {
        let h = harness(snapshot(vec![], vec![]));
        let pattern = format!("{}*", unit_prefix("dir:/srv/web"));
        h.file(&format!("{pattern}.out"), JOURNAL);
        let log = h.read(project(), 100).unwrap();
        assert_eq!(texts(&log)[0], "Started web.service.");
    }

    #[test]
    fn the_logs_of_a_project_are_merged_by_time_and_name_their_source() {
        let parts = (
            vec![
                container("docker", WEB, "web"),
                container("podman", DB, "db"),
            ],
            vec![unit(UnitScope::System, "jobs.service", false)],
        );
        let h = harness(snapshot(parts.0, parts.1));
        h.file(
            &format!("{WEB}.out"),
            "2027-01-01T16:50:26.100000000Z \x1b[32mup\x1b[0m\nno time\n\
             2027-01-01T16:50:26.300000000Z \n2027-01-01T16:50:26.200000000Z to stderr\n",
        );
        h.file(
            &format!("{DB}.out"),
            "WARN of the engine\n2027-01-01T19:50:26.150000000+03:00 ready",
        );
        h.file(
            "jobs.service.out",
            "{\"MESSAGE\":\"tick\",\"__REALTIME_TIMESTAMP\":\"1798822226250000\"}\n",
        );
        let log = h.read(project(), 100).unwrap();
        let lines: Vec<_> = log
            .lines
            .iter()
            .map(|line| (line.source.as_deref().unwrap(), line.text.as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                ("web", "up"),
                ("web", "no time"),
                ("db", "WARN of the engine"),
                ("db", "ready"),
                ("web", "to stderr"),
                ("jobs.service", "tick"),
                ("web", ""),
            ]
        );
        assert!(log.lines[1].at.is_none() && !log.more);
        assert!(h
            .calls()
            .contains(&format!("docker logs --timestamps --tail 101 {WEB}")));
    }

    #[test]
    fn podman_containers_that_log_to_the_journal_are_read_from_there() {
        let h = harness(snapshot(vec![container("podman", WEB, "web")], vec![]));
        h.file("driver", "journald\n");
        h.file(&format!("{WEB}.out"), JOURNAL);
        let log = h.read(of_container("podman", WEB), 100).unwrap();
        assert_eq!(log.lines.len(), 7);
        assert!(h.calls().contains(&format!("CONTAINER_ID_FULL={WEB}")));
        assert!(!h.calls().contains("podman logs"));
    }

    #[test]
    fn a_log_that_may_not_be_read_is_an_error_and_an_empty_one_is_not() {
        let h = harness(snapshot(
            vec![container("docker", WEB, "web")],
            vec![unit(UnitScope::System, "nginx.service", false)],
        ));
        h.file("nginx.service.out", "");
        let log = h.read(of_unit("nginx.service"), 100).unwrap();
        assert_eq!(log, ServiceLog::default());

        h.file(
            "hint",
            "Hint: You are currently not seeing messages from other users and the system.\n",
        );
        match h.read(of_unit("nginx.service"), 100).unwrap_err() {
            AppError::RemoteUnavailable { fix_command, .. } => {
                assert!(fix_command.unwrap().contains("systemd-journal"));
            }
            err => panic!("{err:?}"),
        }

        h.file(&format!("{WEB}.out"), "2027-01-01T16:50:26Z hello\n");
        let log = h.read(project(), 100).unwrap();
        assert_eq!(log.lines.len(), 2);
        assert_eq!(log.lines[1].source.as_deref(), Some("nginx.service"));
        assert!(log.lines[1].text.contains("may not read"), "{log:?}");

        for (said, expected) in [
            ("Error: No such container: x", "no longer there"),
            (
                "permission denied while trying to connect",
                "may not use Docker",
            ),
            ("driver token=abc is odd", "driver token=[redacted] is odd"),
        ] {
            h.file(&format!("{WEB}.err"), said);
            let err = h.read(of_container("docker", WEB), 100).unwrap_err();
            assert!(err.to_string().contains(expected), "{err}");
        }
    }

    #[test]
    fn what_the_snapshot_refuses_or_misspells_is_never_asked_for() {
        let mut denied = unit(UnitScope::System, "ssh.service", false);
        denied.controls.logs = Availability::no("Not yours").fixed_by("sudo x");
        let names = [
            "*.service",
            "-x.service",
            "a b.service",
            "a.socket",
            "ü.service",
        ];
        let mut units: Vec<_> = names.map(|n| unit(UnitScope::User, n, false)).into();
        units.push(denied);
        let odd = vec![
            container("docker", "--help", "a"),
            container("sh", WEB, "b"),
        ];
        let h = harness(snapshot(odd, units));
        for name in names {
            let err = h.read(of_unit(name), 100).unwrap_err();
            assert!(matches!(err, AppError::Unsupported(_)), "{name}: {err:?}");
        }
        assert!(h.read(of_container("docker", "--help"), 1).is_err());
        assert!(h.read(of_container("sh", WEB), 1).is_err());
        let err = h.read(of_unit("ssh.service"), 100).unwrap_err();
        assert!(
            matches!(err, AppError::RemoteUnavailable { message, .. } if message == "Not yours")
        );
        for target in [
            of_unit("other.service"),
            of_container("docker", WEB),
            ControlTarget::Project("dir:/".into()),
        ] {
            let err = h.read(target, 100).unwrap_err();
            assert!(err.to_string().contains("no longer there"), "{err}");
        }
        assert!(h.read(project(), 100).is_err(), "no part can be read");
        assert_eq!(h.calls(), "");
    }

    #[test]
    fn a_log_keeps_to_its_limits_and_says_that_there_is_more() {
        let h = harness(snapshot(vec![container("docker", WEB, "web")], vec![]));
        let read = |lines| h.read(of_container("docker", WEB), lines).unwrap();
        let write = |count: usize, text: &str| {
            let lines = (0..count).map(|n| format!("2027-01-01T16:50:26Z {n} {text}\n"));
            h.file(&format!("{WEB}.out"), &lines.collect::<String>());
        };
        write(11, "x");
        let log = read(10);
        assert_eq!((log.lines.len(), log.more), (10, true));
        assert_eq!(texts(&log)[0], "1 x");
        assert!(!read(11).more);

        write(900, "x");
        assert_eq!(read(usize::MAX).lines.len(), MAX_LINES);

        // Each is cut, and all together are too much.
        write(501, &"é".repeat(3_000));
        let log = read(500);
        let size: usize = log.lines.iter().map(|line| line.text.len()).sum();
        assert!(log.more && size <= MAX_BYTES && size > MAX_BYTES / 2);
        assert!(log
            .lines
            .iter()
            .all(|l| l.text.chars().count() == MAX_CHARS));
        assert!(log.lines.last().unwrap().text.starts_with("500 "));
    }

    #[test]
    fn output_beyond_the_limit_of_the_server_loses_its_beginning_only() {
        let h = harness(snapshot(vec![container("docker", WEB, "web")], vec![]));
        let long = "x".repeat(700_000);
        let time = "2027-01-01T16:50:26Z";
        h.file(
            &format!("{WEB}.out"),
            &format!("{time} a{long}\n{time} b{long}\n{time} end\n"),
        );
        let log = h.read(of_container("docker", WEB), 100).unwrap();
        let starts: Vec<_> = texts(&log).iter().map(|text| &text[..1]).collect();
        assert_eq!(starts, ["b", "e"]);
        assert!(log.more);
    }

    #[test]
    fn hostile_output_neither_panics_nor_passes_for_a_section() {
        let h = harness(snapshot(
            vec![container("docker", WEB, "web")],
            vec![unit(UnitScope::User, "web.service", true)],
        ));
        h.file(
            "web.service.out",
            "{}\n[]\nnull\n{\"MESSAGE\":{\"a\":1},\"__REALTIME_TIMESTAMP\":7}\n\
             {\"MESSAGE\":[\"a\",\"b\"],\"__REALTIME_TIMESTAMP\":\"-9223372036854775808\"}\n\
             {\"MESSAGE\":[300]}\n{\"MESSAGE\":\"\\u001b]0;t\\u0007ok\\u0000\",\"__REALTIME_TIMESTAMP\":\"99999999999999999999\"}\n{\"MESS",
        );
        h.file(
            &format!("{WEB}.out"),
            "@@ld-0 exit-1 1\n@@ld end\n9999-99-99T99:99:99Z é\n9999-12-31T99:99:99Z late\n",
        );
        let log = h.read(project(), 100).unwrap();
        let texts = texts(&log);
        assert!(texts.contains(&"ok") && texts.contains(&"late"));
        assert!(texts.contains(&"@@ld end"), "{texts:?}");
    }

    #[test]
    fn an_agent_reads_a_log_only_with_its_permission() {
        let h = harness(snapshot(vec![container("docker", WEB, "web")], vec![]));
        h.file(&format!("{WEB}.out"), "2027-01-01T16:50:26Z hello\n");
        let target = of_container("docker", WEB);
        let read = || h.runtime.read_remote_log(Actor::Agent, h.id, &target, 10);
        let settings = Settings {
            agent_access: AgentAccess::Control,
            ..h.runtime.settings()
        };
        h.runtime.update_settings(settings).unwrap();
        assert!(matches!(read(), Err(AppError::RemoteAccessDenied(_))));
        assert_eq!(h.calls(), "");
        let access = RemoteAgentAccess {
            read_logs: true,
            ..Default::default()
        };
        h.runtime.set_remote_agent_access(h.id, access).unwrap();
        assert_eq!(texts(&read().unwrap()), ["hello"]);
    }
}
