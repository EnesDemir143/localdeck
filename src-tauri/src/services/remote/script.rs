//! Running LocalDeck's fixed scripts on a remote, or on this machine.
//!
//! A script is a constant of LocalDeck. What changes from call to call (names, folders, commands)
//! goes through its input, one value per line, and is only ever used in double quotes there. So no
//! shell ever parses it, and it doesn't show in the server's list of processes.

use super::probe::valid_identity;
use super::ssh::{self, Failure, Via};
use super::Remotes;
use crate::error::{AppError, AppResult};
use crate::models::{Remote, RemoteId};
use crate::platform::{self, ToolOutput};
use crate::services::runtime::{lock, Runtime};
use crate::services::tunnels::types::ToolCommand;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// Before every script. `$mark` begins each line that names a section.
const PRELUDE: &str = r#"export LC_ALL=C PATH="$PATH:/usr/sbin:/sbin:/usr/local/bin:/snap/bin:$HOME/.local/bin"
"#;
const PRELUDE_REST: &str = r#"[ -n "$XDG_RUNTIME_DIR" ] || export XDG_RUNTIME_DIR="/run/user/$(id -u)"
nonce=$1
[ -n "$nonce" ] || IFS= read -r nonce || exit 1
mark="@@ld-$nonce"
identity() { { [ -s /etc/machine-id ] && cat /etc/machine-id 2>/dev/null || uname -n; } | sha256sum | cut -c1-32; }
"#;

/// A `PATH` chosen for this machine replaces the usual additions.
fn prelude(exact_path: bool) -> String {
    let path = if exact_path {
        "export LC_ALL=C\n"
    } else {
        PRELUDE
    };
    [path, PRELUDE_REST].concat()
}

/// Before a script that changes something: an address may lead to another machine by now.
const SAME_MACHINE: &str = r#"IFS= read -r expected
if [ "$(identity)" != "$expected" ]; then echo "$mark other-machine"; exit 0; fi
"#;

const BEGIN: &str = "echo \"$mark begin\"\n";
const END: &str = "\necho \"$mark end\"\n";

/// Where a script runs.
#[derive(Debug, Clone, Copy)]
pub enum Host<'a> {
    Here,
    Remote(&'a Remote),
}

/// What a script printed, by section. Nothing in it can be trusted: it comes from another machine.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Sections(HashMap<String, Vec<String>>);

impl Sections {
    pub fn parse(output: &str, mark: &str) -> Self {
        let mark = format!("@@ld-{mark} ");
        let mut sections: HashMap<String, Vec<String>> = HashMap::new();
        let mut current = None;
        // Lines before the first section belong to a login message.
        for line in output.lines() {
            if let Some(name) = line.strip_prefix(&mark) {
                // `ports-exit 0` is a section named `ports-exit` with one line.
                let (name, value) = name.split_once(' ').unwrap_or((name, ""));
                let lines = sections.entry(name.to_string()).or_default();
                if !value.is_empty() {
                    lines.push(value.to_string());
                }
                current = Some(name);
            } else if let Some(lines) = current.and_then(|name| sections.get_mut(name)) {
                lines.push(line.to_string());
            }
        }
        Self(sections)
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// Empty when there is no such section.
    pub fn lines(&self, name: &str) -> &[String] {
        self.0.get(name).map(Vec::as_slice).unwrap_or_default()
    }

    pub fn first(&self, name: &str) -> Option<&str> {
        self.lines(name).first().map(String::as_str)
    }
}

/// How a script went that was let run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// To its end.
    Complete(Sections),
    /// It began, or may have begun, and nobody knows how far it got: never take this for a success
    /// or a failure. Holds what it printed until then.
    Lost(Sections),
}

/// What the sections of one call begin with. Otherwise a text on the server, such as the label of a
/// container, could pass for a section.
fn new_mark() -> String {
    format!("{:016x}", RandomState::new().hash_one(()))
}

fn shell_command(script: &str) -> String {
    debug_assert!(!script.contains('\''), "it is sent in single quotes");
    // The login shell passes a single-quoted text on as it is. Only csh and tcsh allow no line break
    // in it. Sending the script encoded would work there too, but look like an attack in the
    // server's logs.
    format!("sh -c '{script}' localdeck")
}

/// The nonce first, then the script's input: it never shows in the server's list of processes.
fn with_mark(mark: &str, input: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(mark.len() + 1 + input.len());
    bytes.extend_from_slice(mark.as_bytes());
    bytes.push(b'\n');
    bytes.extend_from_slice(input);
    bytes
}

/// One value per line.
fn encode(input: &[&str]) -> AppResult<Vec<u8>> {
    if input.iter().any(|value| value.contains(['\n', '\r', '\0'])) {
        return Err(AppError::InvalidInput(
            "A value with a line break can't be sent to a server".into(),
        ));
    }
    Ok(input
        .iter()
        .flat_map(|value| value.bytes().chain(*b"\n"))
        .collect())
}

pub(super) enum Operation<'a> {
    Read,
    Change(&'a AtomicBool),
}

impl Remotes {
    fn ssh(&self) -> Result<PathBuf, Failure> {
        let found = self.paths().ssh;
        found.ok_or_else(|| Failure::new("The `ssh` command was not found."))
    }

    /// Runs `script` at `target`; over the shared connection if `id` names a remote.
    pub(super) fn run(
        &self,
        id: Option<RemoteId>,
        target: &str,
        script: &str,
        input: &[u8],
        timeout: Duration,
        operation: Operation<'_>,
    ) -> AppResult<Answer> {
        let ssh = self.ssh()?;
        let never = AtomicBool::new(false);
        let cancelled = match operation {
            Operation::Read => &never,
            Operation::Change(cancelled) => cancelled,
        };
        loop {
            let mark = new_mark();
            let command = shell_command(script);
            let stdin = with_mark(&mark, input);
            let call = match id {
                Some(id) => Some(self.connections.call(&ssh, id, target)?),
                None => None,
            };
            let via = call
                .as_ref()
                .map_or(Via::Own, |call| Via::Shared(&call.socket));
            let args = ssh::arguments(target, via, &command);
            let output = platform::tool_output_with_input(&ssh, &args, &stdin, timeout, cancelled);
            let reused = call.as_ref().is_some_and(|call| call.reused);
            drop(call);
            let close = || id.into_iter().for_each(|id| self.connections.close(id));
            let output = match output {
                Ok(output) => output,
                Err(AppError::ToolUnavailable(_)) => {
                    close();
                    return Ok(Answer::Lost(Sections::default()));
                }
                Err(err) => return Err(err),
            };
            match answer(&output, &mark) {
                Some(answer) => return Ok(answer),
                // Only a read can be asked again; a change may have happened without its begin.
                None if matches!(operation, Operation::Change(_)) => {
                    if reused {
                        close();
                    }
                    return Ok(Answer::Lost(Sections::default()));
                }
                None if reused => close(),
                None => return Err(ssh::failure(&output, target).into()),
            }
        }
    }
}

/// `None` when we received no start marker. The command may still have run.
fn answer(output: &ToolOutput, mark: &str) -> Option<Answer> {
    let sections = Sections::parse(&output.stdout, mark);
    if sections.has("end") || sections.has("other-machine") {
        return Some(Answer::Complete(sections));
    }
    sections.has("begin").then_some(Answer::Lost(sections))
}

fn other_machine() -> AppError {
    Failure::new(
        "Another machine answers at this address than the one you added. If that is right, remove the remote and add it again.",
    )
    .into()
}

impl Runtime {
    /// Runs a script that only reads.
    pub(crate) fn ask_host(
        &self,
        host: Host,
        script: &'static str,
        input: &[&str],
        timeout: Duration,
    ) -> AppResult<Sections> {
        let never = AtomicBool::new(false);
        let path = self.remotes.local_path();
        let answer = match host {
            Host::Here => {
                let head = prelude(path.is_some());
                let text = [head.as_str(), BEGIN, script, END].concat();
                here(path.as_deref(), &text, &encode(input)?, timeout, &never)?
            }
            Host::Remote(remote) => {
                let head = prelude(false);
                let text = [head.as_str(), BEGIN, script, END].concat();
                self.remotes.run(
                    Some(remote.id),
                    &remote.target,
                    &text,
                    &encode(input)?,
                    timeout,
                    Operation::Read,
                )?
            }
        };
        match (answer, host) {
            (Answer::Complete(sections), _) => Ok(sections),
            (Answer::Lost(_), Host::Remote(remote)) => Err(ssh::no_answer(&remote.target).into()),
            (Answer::Lost(_), Host::Here) => Err(AppError::ToolUnavailable(
                "This machine's services did not answer in time".into(),
            )),
        }
    }

    /// Runs a script that changes something, after making sure that it is still the same machine.
    /// Cancelling stops waiting for it; what it has done by then stays done.
    pub(crate) fn act_on_host(
        &self,
        host: Host,
        script: &'static str,
        input: &[&str],
        timeout: Duration,
        cancelled: &AtomicBool,
    ) -> AppResult<Answer> {
        let Host::Remote(remote) = host else {
            let path = self.remotes.local_path();
            let head = prelude(path.is_some());
            let text = [head.as_str(), BEGIN, script, END].concat();
            return here(path.as_deref(), &text, &encode(input)?, timeout, cancelled);
        };
        let identity = self.known_identity(remote.id)?;
        let input = [&[identity.as_str()], input].concat();
        let head = prelude(false);
        let text = [head.as_str(), SAME_MACHINE, BEGIN, script, END].concat();
        let answer = self.remotes.run(
            Some(remote.id),
            &remote.target,
            &text,
            &encode(&input)?,
            timeout,
            Operation::Change(cancelled),
        )?;
        match answer {
            Answer::Complete(sections) if sections.has("other-machine") => Err(other_machine()),
            answer => Ok(answer),
        }
    }

    /// A tool on a remote that runs as long as LocalDeck holds it, over a connection of its own.
    /// `script` starts it in the background and sets `tool` to its process id. It is ended when the
    /// connection is, which by itself would leave it running.
    pub(crate) fn tool_on_remote(
        &self,
        remote: &Remote,
        script: &'static str,
        input: &[&str],
    ) -> AppResult<ToolCommand> {
        const HOLD: &str = r#"
{ cat; kill "$tool"; } <&3 >/dev/null 2>&1 &
exec 3<&-
trap "kill $tool 2>/dev/null" HUP INT TERM
wait "$tool""#;
        // The tool must not read the input that says when to end it.
        const KEEP_INPUT: &str = "exec 3<&0 </dev/null\n";
        const REFUSE: &str = r#"IFS= read -r expected
if [ "$(identity)" != "$expected" ]; then echo "Another machine answers at this address" >&2; exit 3; fi
"#;
        let identity = self.known_identity(remote.id)?;
        let (read, run) = script.split_once("\n---\n").unwrap_or(("", script));
        let head = prelude(false);
        let text = [head.as_str(), REFUSE, read, "\n", KEEP_INPUT, run, HOLD].concat();
        Ok(ToolCommand {
            program: self.remotes.ssh()?,
            args: ssh::arguments(&remote.target, Via::Own, &shell_command(&text)),
            env: Vec::new(),
            input: Some(encode(
                &[&[new_mark().as_str(), identity.as_str()], input].concat(),
            )?),
        })
    }

    fn known_identity(&self, id: RemoteId) -> AppResult<String> {
        match lock(&self.db).remote_identity(id)? {
            Some(identity) if valid_identity(&identity) => Ok(identity),
            Some(_) => Err(other_machine()),
            None => Err(AppError::InvalidInput(
                "LocalDeck has to read this server once before".into(),
            )),
        }
    }

    /// Compares what the server says it is with what it was. The first answer counts.
    pub(super) fn check_identity(&self, id: RemoteId, found: &str) -> AppResult<()> {
        if !valid_identity(found) {
            return Err(other_machine());
        }
        let mut db = lock(&self.db);
        match db.remote_identity(id)? {
            Some(known) if known == found => Ok(()),
            Some(_) => Err(other_machine()),
            None => db.set_remote_identity(id, found),
        }
    }
}

fn here(
    path: Option<&OsStr>,
    script: &str,
    input: &[u8],
    timeout: Duration,
    cancelled: &AtomicBool,
) -> AppResult<Answer> {
    let mark = new_mark();
    let args: [OsString; 3] = ["-c".into(), script.into(), "localdeck".into()];
    let stdin = with_mark(&mark, input);
    let sh = Path::new("/bin/sh");
    match platform::tool_output_with_input_in(sh, &args, path, &stdin, timeout, cancelled) {
        Ok(output) => Ok(answer(&output, &mark).unwrap_or(Answer::Lost(Sections::default()))),
        Err(AppError::ToolUnavailable(_)) => Ok(Answer::Lost(Sections::default())),
        Err(err) => Err(err),
    }
}

/// The reading script for a server that isn't a remote yet.
pub(super) fn read_only(script: &str) -> String {
    let head = prelude(false);
    [head.as_str(), BEGIN, script, END].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::project_detector::DetectorConfig;
    use crate::engine::Engine;
    use crate::persistence::Database;
    use crate::services::remote::SshPaths;
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    const SOON: Duration = Duration::from_secs(10);

    /// `ssh` that runs the command here, as a server's login shell would.
    const SSH: &str = r#"#!/bin/sh
for last; do :; done
case "$*" in
*" -oControlMaster=yes "*)
	for arg; do case "$arg" in -oControlPath=*) socket=${arg#*=} ;; esac; done
	echo shared >>"$(dirname "$0")/calls"
	: >"$socket" ;;
*) echo call >>"$(dirname "$0")/calls" ;;
esac
exec sh -c "$last"
"#;

    /// Runs the command, but loses all output as a cut connection does before `begin`.
    const LOSE: &str = r#"#!/bin/sh
here=$(dirname "$0")
for last; do :; done
case "$*" in
*" -oControlMaster=yes "*)
	for arg; do case "$arg" in -oControlPath=*) socket=${arg#*=} ;; esac; done
	echo shared >>"$here/calls"
	: >"$socket"
	exec cat >/dev/null
	;;
esac
echo call >>"$here/calls"
exec sh -c "$last" >/dev/null 2>&1
"#;

    struct Harness {
        runtime: Runtime,
        remote: Remote,
        tmp: tempfile::TempDir,
    }

    fn harness() -> Harness {
        let tmp = tempfile::tempdir().unwrap();
        let ssh = tmp.path().join("ssh");
        std::fs::write(&ssh, SSH).unwrap();
        std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let engine = Engine::new(DetectorConfig::default());
        let runtime = Runtime::new(Database::open_in_memory().unwrap(), engine).unwrap();
        runtime.set_ssh_paths(SshPaths {
            ssh: Some(ssh),
            config: None,
        });
        let here = runtime.ask_host(Host::Here, "identity", &[], SOON).unwrap();
        let identity = here.first("begin").unwrap().to_string();
        assert_eq!(identity.len(), 32);
        let added = lock(&runtime.db).insert_remote("box", "box", &identity, 1);
        Harness {
            remote: added.unwrap().unwrap(),
            runtime,
            tmp,
        }
    }

    impl Harness {
        fn act(&self, script: &'static str, input: &[&str]) -> AppResult<Answer> {
            let never = AtomicBool::new(false);
            let host = Host::Remote(&self.remote);
            self.runtime.act_on_host(host, script, input, SOON, &never)
        }

        fn calls(&self) -> String {
            let calls = std::fs::read_to_string(self.tmp.path().join("calls"));
            calls.unwrap_or_default().replace('\n', " ")
        }
    }

    #[test]
    fn input_stays_text_whatever_is_in_it() {
        let h = harness();
        let nasty = "a  b; $(touch /tmp/x) `id` \"q\" \\ \u{27}s * -n @@ld-0 end";
        let script =
            r#"IFS= read -r one; IFS= read -r two; echo "$mark said"; printf "%s\n" "$two" "$one""#;
        let Answer::Complete(sections) = h.act(script, &[nasty, ""]).unwrap() else {
            panic!("lost");
        };
        assert_eq!(sections.lines("said"), ["", nasty]);
        let err = h.act(script, &["a\nb", ""]).unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)), "{err:?}");
    }

    #[test]
    fn calls_share_one_connection_and_survive_losing_it() {
        let h = harness();
        for _ in 0..2 {
            h.act("true", &[]).unwrap();
        }
        assert_eq!(h.calls(), "shared call call ");
        h.runtime.close_remotes();
        h.act("true", &[]).unwrap();
        assert_eq!(h.calls(), "shared call call shared call ");
    }

    #[test]
    fn a_change_that_never_showed_its_begin_is_lost_and_not_run_again() {
        let h = harness();
        let ssh = h.tmp.path().join("ssh");
        std::fs::write(&ssh, LOSE).unwrap();
        std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let file = h.tmp.path().join("ran");
        let script = "IFS= read -r file; echo run >>\"$file\"";
        let input = [file.to_str().unwrap()];
        for expected in [1, 2] {
            let answer = h.act(script, &input).unwrap();
            assert!(matches!(answer, Answer::Lost(_)));
            assert_eq!(
                std::fs::read_to_string(&file).unwrap().lines().count(),
                expected,
                "it must not run again"
            );
        }
        assert_eq!(h.calls().matches("call").count(), 2);
        assert_eq!(h.calls().matches("shared").count(), 1);
    }

    #[test]
    fn a_machine_identity_must_be_a_hash_to_be_used() {
        let h = harness();
        let known = h.runtime.known_identity(h.remote.id).unwrap();
        assert!(valid_identity(&known));
        for bad in ["", "machine-one", &"a".repeat(31), &"g".repeat(32)] {
            lock(&h.runtime.db)
                .set_remote_identity(h.remote.id, &known)
                .unwrap();
            assert!(h.runtime.check_identity(h.remote.id, bad).is_err());
            assert_eq!(
                lock(&h.runtime.db)
                    .remote_identity(h.remote.id)
                    .unwrap()
                    .as_deref(),
                Some(known.as_str())
            );
            lock(&h.runtime.db)
                .set_remote_identity(h.remote.id, bad)
                .unwrap();
            let file = h.tmp.path().join("done");
            let script = r#"IFS= read -r file; : >"$file""#;
            let err = h.act(script, &[file.to_str().unwrap()]).unwrap_err();
            assert!(
                err.to_string().contains("Another machine"),
                "{bad:?}: {err}"
            );
            assert!(!file.exists(), "{bad:?}");
        }
        lock(&h.runtime.db)
            .set_remote_identity(h.remote.id, &"0".repeat(32))
            .unwrap();
        let file = h.tmp.path().join("done");
        let script = r#"IFS= read -r file; : >"$file""#;
        let err = h.act(script, &[file.to_str().unwrap()]).unwrap_err();
        assert!(err.to_string().contains("Another machine"), "{err}");
        assert!(!file.exists());
    }

    #[test]
    fn nothing_is_done_on_another_machine() {
        let h = harness();
        lock(&h.runtime.db)
            .set_remote_identity(h.remote.id, "someone else")
            .unwrap();
        let file = h.tmp.path().join("done");
        let script = r#"IFS= read -r file; : >"$file""#;
        let err = h.act(script, &[file.to_str().unwrap()]).unwrap_err();
        assert!(err.to_string().contains("Another machine"), "{err}");
        assert!(!file.exists());
    }

    #[test]
    fn what_was_cut_off_is_lost_and_neither_done_nor_failed() {
        let h = harness();
        let answer = h.act(r#"echo "$mark half"; kill -9 $$"#, &[]).unwrap();
        assert!(matches!(answer, Answer::Lost(sections) if sections.has("half")));
        let never = AtomicBool::new(false);
        let host = Host::Remote(&h.remote);
        let short = Duration::from_millis(300);
        let hangs = h.runtime.act_on_host(host, "sleep 30", &[], short, &never);
        assert_eq!(hangs.unwrap(), Answer::Lost(Sections::default()));
        let asked = h.runtime.ask_host(host, "sleep 30", &[], short);
        assert!(matches!(asked, Err(AppError::RemoteUnavailable { .. })));
    }

    /// The end of an SSH connection doesn't end what it started on the server.
    #[test]
    fn a_held_tool_ends_with_its_input_and_its_end_ends_the_call() {
        let h = harness();
        let script =
            "IFS= read -r word\n---\necho \"$word\"; sleep 30 & tool=$!; echo \"pid $tool\"";
        let command = h.runtime.tool_on_remote(&h.remote, script, &["hello"]);
        let ToolCommand {
            program,
            args,
            input,
            ..
        } = command.unwrap();
        let start = || {
            let input = input.as_deref().unwrap();
            platform::spawn_tool_with_input(&program, &args, &[], input).unwrap()
        };
        let mut child = start();
        let mut out = child.stdout.take().unwrap();
        let mut said = String::new();
        while said.matches('\n').count() < 2 {
            let mut byte = [0];
            out.read_exact(&mut byte).unwrap();
            said.push(byte[0] as char);
        }
        assert!(said.starts_with("hello\npid "), "{said}");
        let begun = Instant::now();
        drop(child.stdin.take());
        out.read_to_string(&mut said).unwrap();
        child.wait().unwrap();
        assert!(begun.elapsed() < SOON);

        let script = "sh -c \"exit 4\" & tool=$!";
        let command = h.runtime.tool_on_remote(&h.remote, script, &[]).unwrap();
        let input = command.input.as_deref().unwrap();
        let mut child =
            platform::spawn_tool_with_input(&command.program, &command.args, &[], input).unwrap();
        let mut out = child.stdout.take().unwrap();
        // Its input is still open, which must not keep the call open.
        out.read_to_string(&mut String::new()).unwrap();
        platform::await_exit(&child);
        assert_eq!(child.wait().unwrap().code(), Some(4));
    }

    /// An earlier script never ended on a folder it was not allowed to read.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_real_probe_ends_and_can_be_read() {
        let script = read_only(super::super::PROBE);
        let never = AtomicBool::new(false);
        let answer = here(None, &script, b"", Duration::from_secs(20), &never).unwrap();
        let Answer::Complete(sections) = answer else {
            panic!("lost");
        };
        let facts = super::super::probe::parse(&sections).unwrap();
        assert!(facts.processes.contains_key(&std::process::id()));
    }
}
