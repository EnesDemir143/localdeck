//! What the account may use on a machine, from what `probe.sh` tried there.

use super::probe::clean;
use super::script::Sections;
use crate::models::{Availability, HostCapabilities};

/// Who LocalDeck is on that machine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    /// `None` when it isn't known, which is never taken for root.
    pub uid: Option<u32>,
    /// Safe to put into a command that is shown.
    pub name: String,
    pub home: String,
}

impl Account {
    pub fn parse(sections: &Sections) -> Self {
        let line = |at: usize| sections.lines("account").get(at).map(String::as_str);
        let name = line(1).unwrap_or_default();
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
        let is_name = !name.is_empty() && !name.starts_with('-') && name.bytes().all(plain);
        Self {
            uid: line(0).and_then(|uid| uid.parse().ok()),
            name: if is_name { name } else { "$USER" }.to_string(),
            home: line(2).map(clean).unwrap_or_default(),
        }
    }

    pub fn is_root(&self) -> bool {
        self.uid == Some(0)
    }

    /// A command that needs an administrator, as this account has to type it.
    pub fn as_root(&self, command: &str) -> String {
        if self.is_root() {
            command.to_string()
        } else {
            format!("sudo {command}")
        }
    }
}

pub struct Capabilities {
    pub shown: HostCapabilities,
    /// The log of system services, which takes more than that of one's own.
    pub system_log: Availability,
}

pub fn parse(sections: &Sections, account: &Account) -> Capabilities {
    let exit = |name: &str| sections.first(name);
    let no_systemd = || Availability::no("This machine doesn't use systemd.");

    let (mut user_units, mut system_units, mut start_commands) =
        (no_systemd(), no_systemd(), no_systemd());
    if sections.has("systemd") {
        system_units = if account.is_root() || exit("polkit") == Some("0") {
            Availability::yes()
        } else {
            Availability::no("This account may not control system services without a password.")
        };
        let linger = account.as_root(&format!("loginctl enable-linger {}", account.name));
        user_units = if exit("user-units-exit") == Some("0") {
            Availability::yes()
        } else {
            Availability::no("This account has no service manager of its own running.")
                .fixed_by(&linger)
        };
        start_commands = if !user_units.available {
            user_units.clone()
        } else if sections.first("linger") == Some("Linger=yes") {
            Availability::yes()
        } else {
            Availability::no("What this account starts would end when it logs out.")
                .fixed_by(&linger)
        };
    }

    let readable = |what: &str| sections.lines("journal").iter().any(|line| line == what);
    let join = || account.as_root(&format!("usermod -aG systemd-journal {}", account.name));
    let journal = if !sections.has("journal") {
        Availability::no("This machine has no systemd journal.")
    } else if readable("user") || readable("system") {
        Availability::yes()
    } else {
        Availability::no("This account may not read the systemd journal.").fixed_by(join())
    };
    let system_log = if !journal.available || readable("system") {
        journal.clone()
    } else {
        Availability::no("This account may only read the logs of its own services.")
            .fixed_by(join())
    };

    Capabilities {
        system_log,
        shown: HostCapabilities {
            user_units,
            system_units,
            journal,
            docker: engine(sections, account, "docker", "Docker"),
            podman: engine(sections, account, "podman", "Podman"),
            start_commands,
        },
    }
}

fn engine(sections: &Sections, account: &Account, command: &str, name: &str) -> Availability {
    if !sections.has(command) {
        return Availability::no(format!("{name} isn't installed."));
    }
    if sections.first(&format!("{command}-exit")) == Some("0") {
        return Availability::yes();
    }
    let said = |text: &str| {
        let mut lines = sections.lines(command).iter();
        lines.any(|line| line.to_ascii_lowercase().contains(text))
    };
    if said("permission denied") {
        let denied = Availability::no(format!("This account may not use {name}."));
        return match command {
            "docker" => {
                denied.fixed_by(account.as_root(&format!("usermod -aG docker {}", account.name)))
            }
            _ => denied,
        };
    }
    if said("cannot connect to the docker daemon") || said("failed to connect to the docker api") {
        return Availability::no(format!("{name} isn't running."))
            .fixed_by(account.as_root("systemctl start docker"));
    }
    Availability::no(format!("{name} gave no answer."))
}
