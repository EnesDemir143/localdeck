//! Acting on units and containers, and looking until the machine shows what was wanted. The same for
//! a remote and for this machine.

use super::parts::{by_kind, ordered, verdict, Kind, Look, Looks, Part, State, Verdict};
use super::scripts::{ACT, LAST_WORDS, LOOK};
use crate::error::{AppError, AppResult};
use crate::models::{ActionOutcome, ActionResult, ControlAction};
use crate::services::remote::probe::clean;
use crate::services::remote::{Actor, Answer, Host, Permission, Sections};
use crate::services::runtime::Runtime;
use crate::services::tunnels::log::{plain_text, redact};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const LOOK_TIMEOUT: Duration = Duration::from_secs(10);
/// How late a cancelled wait may notice it.
const NOTICE: Duration = Duration::from_millis(20);
const MAX_WORDS: usize = 5;
const MAX_WORD_CHARS: usize = 300;

/// How long to wait for what. Shorter in tests.
#[derive(Debug, Clone, Copy)]
pub struct Waits {
    /// A container's engine gives it 10 seconds before it ends it itself.
    pub stop: Duration,
    pub start: Duration,
    /// What was started counts as running when it still does after this time.
    pub settle: Duration,
    /// Between two looks.
    pub pause: Duration,
}

impl Default for Waits {
    fn default() -> Self {
        Self {
            stop: Duration::from_secs(30),
            start: Duration::from_secs(45),
            settle: Duration::from_millis(1_500),
            pause: Duration::from_millis(400),
        }
    }
}

impl Waits {
    pub fn of(&self, action: ControlAction) -> Duration {
        match action {
            ControlAction::Stop | ControlAction::ForceStop => self.stop,
            // It stops first.
            ControlAction::Restart => self.stop + self.start,
            ControlAction::Start => self.start,
        }
    }
}

/// Where something is done, and for whom.
#[derive(Clone, Copy)]
pub struct Job<'a> {
    pub host: Host<'a>,
    pub waits: Waits,
    pub cancelled: &'a AtomicBool,
    /// Who acts: what they may show is asked again when a log is about to be read.
    pub actor: Actor,
}

/// What is waited for.
pub struct Wanted<'a> {
    pub action: ControlAction,
    /// What the user knows it as.
    pub name: &'a str,
    pub parts: &'a [Part],
    pub before: &'a Looks,
    /// See [`verdict`].
    pub begun: bool,
    pub until: Instant,
}

pub fn done(message: String) -> ActionOutcome {
    ActionOutcome {
        result: ActionResult::Done,
        message,
    }
}

pub fn unconfirmed(message: String) -> ActionOutcome {
    ActionOutcome {
        result: ActionResult::Unconfirmed,
        message,
    }
}

fn stops(action: ControlAction) -> bool {
    matches!(action, ControlAction::Stop | ControlAction::ForceStop)
}

/// The names of each kind, as [`LOOK`] and [`ACT`] read them.
fn push_groups<'a>(input: &mut Vec<&'a str>, groups: &[(Kind, Vec<&'a str>)]) {
    for (kind, names) in groups {
        input.push(kind.word());
        input.extend(names);
        input.push("");
    }
    input.push("");
}

impl Job<'_> {
    fn pause(&self) -> AppResult<()> {
        let until = Instant::now() + self.waits.pause;
        loop {
            if self.cancelled.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(NOTICE));
        }
    }
}

impl Runtime {
    /// Does `action` to all `parts` of `name`, which its caller has looked up just now, and waits for
    /// the machine to show it. An error means that it was refused or that a part failed.
    pub(crate) fn control_parts(
        &self,
        job: &Job,
        name: &str,
        parts: &[Part],
        action: ControlAction,
    ) -> AppResult<ActionOutcome> {
        let before = self.look_at(job, parts)?;
        self.check_permission(job, Permission::Control)?;
        let time = job.waits.of(action);
        let until = Instant::now() + time;
        let answer = self.act_on(job, parts, &before.parts, action, time)?;
        let begun = match &answer {
            Answer::Complete(sections) => {
                if let Some(refusal) = refusal(sections) {
                    // Something that ended by itself in between can't be stopped any more.
                    let over = stops(action)
                        && self.look_at(job, parts).is_ok_and(|looks| looks.all_down());
                    if !over {
                        return Err(AppError::ToolUnavailable(refusal));
                    }
                }
                true
            }
            Answer::Lost(_) => false,
        };
        self.await_parts(
            job,
            &Wanted {
                action,
                name,
                parts,
                before: &before,
                begun,
                until,
            },
        )
    }

    fn act_on(
        &self,
        job: &Job,
        parts: &[Part],
        before: &[Look],
        action: ControlAction,
        timeout: Duration,
    ) -> AppResult<Answer> {
        let mut input = vec![match action {
            ControlAction::Start => "start",
            ControlAction::Stop => "stop",
            ControlAction::Restart => "restart",
            ControlAction::ForceStop => "force",
        }];
        push_groups(&mut input, &ordered(parts, before, action));
        self.act_on_host(job.host, ACT, &input, timeout, job.cancelled)
    }

    /// Reads, but as an action does: it can be cancelled, and never takes another machine at the same
    /// address for this one.
    pub(super) fn look_at(&self, job: &Job, parts: &[Part]) -> AppResult<Looks> {
        let mut input = Vec::new();
        let all: Vec<usize> = (0..parts.len()).collect();
        push_groups(&mut input, &by_kind(parts, &all));
        match self.act_on_host(job.host, LOOK, &input, LOOK_TIMEOUT, job.cancelled)? {
            Answer::Complete(sections) => Looks::parse(&sections, parts),
            Answer::Lost(_) => Err(AppError::ToolUnavailable(
                match job.host {
                    Host::Here => "This machine did not answer in time.",
                    Host::Remote(_) => "The server did not answer in time.",
                }
                .into(),
            )),
        }
    }

    pub(super) fn await_parts(&self, job: &Job, wanted: &Wanted) -> AppResult<ActionOutcome> {
        let Wanted {
            action,
            name,
            parts,
            ..
        } = *wanted;
        let settle = if stops(action) {
            Duration::ZERO
        } else {
            job.waits.settle
        };
        let mut steady: Option<(Instant, Looks)> = None;
        loop {
            // What is down after a lost connection is unknown, never stopped.
            let looks = match self.look_at(job, parts) {
                Ok(looks) => Some(looks),
                Err(AppError::Cancelled) => return Err(AppError::Cancelled),
                Err(_) => None,
            };
            let verdicts: Vec<Verdict> = looks
                .iter()
                .flat_map(|looks| wanted.before.parts.iter().zip(&looks.parts))
                .map(|(before, now)| verdict(action, wanted.begun, before, now))
                .collect();
            for (part, verdict) in parts.iter().zip(&verdicts) {
                match verdict {
                    Verdict::Failed(why) => {
                        let message = format!("`{}` {why}.", part.label);
                        let words = self.end_of_log(job, part, wanted.before.at);
                        return Err(AppError::ToolUnavailable(message + &words));
                    }
                    // Its end was not what it was started for, but it may have started something.
                    Verdict::Ended if part.transient => {
                        let message = format!("`{}` ended at once, without an error.", part.label);
                        let words = self.end_of_log(job, part, wanted.before.at);
                        return Ok(unconfirmed(message + &words));
                    }
                    _ => {}
                }
            }
            let reached = !verdicts.contains(&Verdict::NotYet);
            match looks {
                Some(looks) if reached => {
                    let since = match &steady {
                        Some((since, same)) if same.parts == looks.parts => *since,
                        _ => Instant::now(),
                    };
                    if since.elapsed() >= settle {
                        let ended = verdicts.iter().all(|verdict| *verdict == Verdict::Ended);
                        return Ok(done(match action {
                            _ if ended => format!("{name} ran and ended without an error."),
                            ControlAction::Start => format!("{name} is running."),
                            ControlAction::Restart => format!("{name} was restarted."),
                            ControlAction::Stop => format!("{name} has stopped."),
                            ControlAction::ForceStop => format!("{name} was ended."),
                        }));
                    }
                    steady = Some((since, looks));
                }
                looks => {
                    steady = None;
                    if Instant::now() >= wanted.until {
                        return Ok(unconfirmed(still_waiting(
                            wanted,
                            looks.as_ref(),
                            &job.waits,
                        )));
                    }
                }
            }
            job.pause()?;
        }
    }

    /// The end of what a part said since `since`, to follow a message about it. Empty if that can't
    /// be had.
    fn end_of_log(&self, job: &Job, part: &Part, since: u64) -> String {
        if self.check_permission(job, Permission::ReadLogs).is_err() {
            return String::new();
        }
        let since = since.to_string();
        let input = [part.kind.word(), &part.name, &since];
        let sections = match self.ask_host(job.host, LAST_WORDS, &input, LOOK_TIMEOUT) {
            Ok(sections) => sections,
            Err(_) => return String::new(),
        };
        let lines: Vec<String> = sections
            .lines("words")
            .iter()
            .map(|line| {
                redact(&plain_text(line))
                    .chars()
                    .take(MAX_WORD_CHARS)
                    .collect()
            })
            .filter(|line: &String| !line.trim().is_empty())
            .collect();
        let from = lines.len().saturating_sub(MAX_WORDS);
        lines[from..]
            .iter()
            .map(|line| format!("\n{line}"))
            .collect()
    }
}

/// Why the machine didn't do what it was asked.
fn refusal(sections: &Sections) -> Option<String> {
    if sections.lines("exit").iter().all(|code| code == "0") {
        return None;
    }
    let mut said = sections.lines("said").iter().map(|line| clean(line));
    let said = said.rfind(|line| !line.is_empty());
    Some(said.map_or_else(
        || "It refused this without a reason.".into(),
        |said| redact(&said),
    ))
}

fn still_waiting(wanted: &Wanted, looks: Option<&Looks>, waits: &Waits) -> String {
    let (action, name) = (wanted.action, wanted.name);
    let Some(looks) = looks else {
        let question = match action {
            ControlAction::Stop | ControlAction::ForceStop => "has stopped",
            ControlAction::Start => "is running",
            ControlAction::Restart => "was restarted",
        };
        return format!("The connection was lost, so nobody knows whether {name} {question}.");
    };
    let mut all = wanted
        .parts
        .iter()
        .zip(&wanted.before.parts)
        .zip(&looks.parts);
    let late = all.find_map(|((part, before), now)| {
        let late = verdict(action, wanted.begun, before, now) == Verdict::NotYet;
        late.then_some((part.label.as_str(), now.state))
    });
    let (late, state) = late.unwrap_or((name, State::Changing));
    let seconds = waits.of(action).as_secs();
    match action {
        ControlAction::Stop => format!(
            "{late} was asked to stop and still runs after {seconds} seconds. Force stop ends it at once."
        ),
        ControlAction::ForceStop => format!("{late} still runs after {seconds} seconds."),
        ControlAction::Restart if state == State::Changing => {
            format!("{late} is still on its way after {seconds} seconds.")
        }
        ControlAction::Restart => format!("{late} has not restarted after {seconds} seconds."),
        ControlAction::Start => format!("{late} is not running after {seconds} seconds."),
    }
}
