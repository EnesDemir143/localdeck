//! How busy the processors were between two looks at a machine. Kept in memory only.

use super::probe::Facts;
use std::collections::HashMap;
use std::hash::Hash;

/// Closer together than this, a tick of the clock more or less would change the answer.
const SHORTEST: f64 = 1.0;
/// Further apart, it would no longer be about now.
const LONGEST: f64 = 180.0;

/// Seconds of processor time, and what tells its owner from a later one with the same number.
type Used<K, B> = HashMap<K, (B, f64)>;

struct Sample {
    /// Seconds since the machine started.
    at: f64,
    processes: Used<u32, u64>,
    units: Used<String, u32>,
}

#[derive(Default)]
pub struct Samples {
    last: Option<Sample>,
    before: Option<Sample>,
}

/// In percent of one core; what isn't here has been seen only once.
#[derive(Debug, Default)]
pub struct Usage {
    pub processes: HashMap<u32, f32>,
    /// By id.
    pub units: HashMap<String, f32>,
}

impl Samples {
    pub fn add(&mut self, facts: &Facts) -> Usage {
        let Some(clock) = facts.clock else {
            return Usage::default();
        };
        let now = Sample {
            at: clock.uptime,
            processes: facts
                .processes
                .iter()
                .map(|(pid, p)| (*pid, (p.started, p.ticks as f64 / clock.ticks_per_second)))
                .collect(),
            units: facts
                .units
                .iter()
                .filter_map(|unit| {
                    let used = unit.cpu_nanos? as f64 / 1e9;
                    Some((unit.id(), (unit.main_pid, used)))
                })
                .collect(),
        };
        let apart = |sample: &Sample| now.at - sample.at;
        // Two looks right after each other are both compared with the one before them.
        if self.last.as_ref().is_some_and(|last| {
            let apart = apart(last);
            (0.0..SHORTEST).contains(&apart)
        }) {
            return usage(self.before.as_ref(), &now);
        }
        let usage = usage(self.last.as_ref(), &now);
        self.before = self.last.replace(now);
        usage
    }
}

fn usage(before: Option<&Sample>, now: &Sample) -> Usage {
    let Some(before) = before else {
        return Usage::default();
    };
    let seconds = now.at - before.at;
    // A machine that was started again counts from zero.
    if !(SHORTEST..=LONGEST).contains(&seconds) {
        return Usage::default();
    }
    Usage {
        processes: compare(&before.processes, &now.processes, seconds),
        units: compare(&before.units, &now.units, seconds),
    }
}

fn compare<K: Hash + Eq + Clone, B: PartialEq>(
    before: &Used<K, B>,
    now: &Used<K, B>,
    seconds: f64,
) -> HashMap<K, f32> {
    let percent = |(key, (born, used)): (&K, &(B, f64))| {
        let (born_before, used_before) = before.get(key)?;
        let more = used - used_before;
        (born == born_before && more >= 0.0)
            .then(|| (key.clone(), (more / seconds * 100.0).min(100_000.0) as f32))
    };
    now.iter().filter_map(percent).collect()
}

#[cfg(test)]
mod tests {
    use super::super::probe::{Clock, Process};
    use super::*;

    fn look(uptime: f64, processes: &[(u32, u64, u64)]) -> Facts {
        let process = |&(pid, started, ticks): &(u32, u64, u64)| {
            let process = Process {
                started,
                ticks,
                ..Process::default()
            };
            (pid, process)
        };
        Facts {
            clock: Some(Clock {
                uptime,
                ticks_per_second: 100.0,
            }),
            processes: processes.iter().map(process).collect(),
            ..Facts::default()
        }
    }

    #[test]
    fn two_looks_tell_how_busy_a_process_is_and_a_reused_number_tells_nothing() {
        let mut samples = Samples::default();
        let first = samples.add(&look(100.0, &[(1, 5, 1_000), (2, 6, 50), (3, 7, 0)]));
        assert!(first.processes.is_empty(), "nothing to compare with");
        // 2 is another process by now, 3 has ended and 4 is new.
        let second = samples.add(&look(104.0, &[(1, 5, 1_600), (2, 9_000, 9_000), (4, 8, 7)]));
        assert_eq!(second.processes, HashMap::from([(1, 150.0)]));
    }

    #[test]
    fn a_look_right_after_another_keeps_the_answer() {
        let mut samples = Samples::default();
        for (uptime, ticks) in [(100.0, 0), (110.0, 500)] {
            samples.add(&look(uptime, &[(1, 5, ticks)]));
        }
        // One tick in 20 ms would be 50 %.
        let soon = samples.add(&look(110.02, &[(1, 5, 501)]));
        assert!((soon.processes[&1] - 50.0).abs() < 0.2, "{soon:?}");
        let later = samples.add(&look(112.0, &[(1, 5, 502)]));
        assert_eq!(later.processes[&1], 1.0, "against 110, not 110.02");
    }

    #[test]
    fn a_restarted_machine_and_a_long_pause_start_over() {
        let mut samples = Samples::default();
        samples.add(&look(1_000.0, &[(1, 5, 100)]));
        let after_boot = samples.add(&look(30.0, &[(1, 5, 200)]));
        assert!(after_boot.processes.is_empty());
        let same_boot = samples.add(&look(40.0, &[(1, 5, 300)]));
        assert_eq!(same_boot.processes[&1], 10.0);
        let much_later = samples.add(&look(4_000.0, &[(1, 5, 9_000)]));
        assert!(much_later.processes.is_empty());
    }
}
