//! Who asks for something on a remote, and whether they may. Every action on a remote goes through
//! here, so that an agent can't reach one by another way.

use crate::error::{AppError, AppResult};
use crate::models::{AgentAccess, Remote, RemoteAgentAccess, RemoteId};
use crate::services::runtime::{lock, Runtime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    /// In LocalDeck itself. Only limited by what the server allows.
    User,
    /// Through MCP.
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    ReadLogs,
    Control,
    ForwardPorts,
    PrivateTunnels,
    PublicTunnels,
}

impl Permission {
    fn given(self, access: RemoteAgentAccess) -> bool {
        match self {
            Self::ReadLogs => access.read_logs,
            Self::Control => access.control,
            Self::ForwardPorts => access.forward_ports,
            Self::PrivateTunnels => access.private_tunnels,
            Self::PublicTunnels => access.public_tunnels,
        }
    }

    /// As the switch in the remote's settings is called.
    fn label(self) -> &'static str {
        match self {
            Self::ReadLogs => "Read logs",
            Self::Control => "Start, stop and restart",
            Self::ForwardPorts => "SSH port forwarding",
            Self::PrivateTunnels => "Private tunnels",
            Self::PublicTunnels => "Public exposure",
        }
    }
}

impl Runtime {
    pub fn remote(&self, id: RemoteId) -> AppResult<Remote> {
        let remotes = lock(&self.db).list_remotes()?;
        let found = remotes.into_iter().find(|remote| remote.id == id);
        found.ok_or(AppError::RemoteNotFound { id })
    }

    /// The remote, if `actor` may do this there right now.
    pub fn allow_on_remote(
        &self,
        actor: Actor,
        id: RemoteId,
        permission: Permission,
    ) -> AppResult<Remote> {
        let remote = self.remote(id)?;
        let allowed = actor == Actor::User
            || (self.settings().agent_access == AgentAccess::Control
                && permission.given(remote.agent_access));
        if allowed {
            return Ok(remote);
        }
        let name = remote.alias.as_ref().unwrap_or(&remote.name);
        Err(AppError::RemoteAccessDenied(format!(
            "Agents may not do this on {name}. The user can allow \"{}\" in LocalDeck, in the settings of {name}, with Settings > Agent access on Control.",
            permission.label()
        )))
    }

    pub fn set_remote_alias(&self, id: RemoteId, alias: Option<String>) -> AppResult<Remote> {
        let alias = alias.map(|alias| super::probe::clean(&alias));
        let alias = alias.filter(|alias| !alias.is_empty());
        lock(&self.db).set_remote_alias(id, alias.as_deref())?;
        self.remote(id)
    }

    pub fn set_remote_agent_access(
        &self,
        id: RemoteId,
        access: RemoteAgentAccess,
    ) -> AppResult<Remote> {
        lock(&self.db).set_remote_agent_access(id, access)?;
        self.remote(id)
    }

    pub fn order_remotes(&self, ids: &[RemoteId]) -> AppResult<Vec<Remote>> {
        lock(&self.db).order_remotes(ids)?;
        self.list_remotes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::project_detector::DetectorConfig;
    use crate::engine::Engine;
    use crate::models::Settings;
    use crate::persistence::Database;

    const ALL: [Permission; 5] = [
        Permission::ReadLogs,
        Permission::Control,
        Permission::ForwardPorts,
        Permission::PrivateTunnels,
        Permission::PublicTunnels,
    ];

    #[test]
    fn a_switch_gives_an_agent_its_own_permission_and_only_with_control() {
        let mut db = Database::open_in_memory().unwrap();
        let id = db.insert_remote("box", "box", "m", 1).unwrap().unwrap().id;
        let other = db.insert_remote("b2", "b2", "m", 1).unwrap().unwrap().id;
        let runtime = Runtime::new(db, Engine::new(DetectorConfig::default())).unwrap();
        let allowed = |actor, id| -> Vec<Permission> {
            let may = |p: &Permission| match runtime.allow_on_remote(actor, id, *p) {
                Ok(_) => true,
                Err(AppError::RemoteAccessDenied(_)) => false,
                Err(err) => panic!("{err}"),
            };
            ALL.into_iter().filter(may).collect()
        };
        let level = |agent_access| {
            let settings = Settings {
                agent_access,
                ..runtime.settings()
            };
            runtime.update_settings(settings).unwrap();
        };
        let switches = [
            RemoteAgentAccess {
                read_logs: true,
                ..Default::default()
            },
            RemoteAgentAccess {
                control: true,
                ..Default::default()
            },
            RemoteAgentAccess {
                forward_ports: true,
                ..Default::default()
            },
            RemoteAgentAccess {
                private_tunnels: true,
                ..Default::default()
            },
            RemoteAgentAccess {
                public_tunnels: true,
                ..Default::default()
            },
        ];
        level(AgentAccess::Control);
        assert!(allowed(Actor::Agent, id).is_empty(), "off by default");
        for (access, permission) in switches.into_iter().zip(ALL) {
            runtime.set_remote_agent_access(id, access).unwrap();
            assert_eq!(allowed(Actor::Agent, id), [permission]);
            assert!(allowed(Actor::Agent, other).is_empty(), "only that remote");
            level(AgentAccess::Read);
            assert!(allowed(Actor::Agent, id).is_empty(), "{permission:?}");
            level(AgentAccess::Control);
        }
        level(AgentAccess::Off);
        assert_eq!(allowed(Actor::User, other), ALL, "never limits the user");
        let gone = runtime.allow_on_remote(Actor::User, 99, Permission::Control);
        assert!(matches!(gone, Err(AppError::RemoteNotFound { id: 99 })));
    }
}
