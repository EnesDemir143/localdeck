//! Sharing a port of a remote, and opening one on this machine.

use super::access::Actor;
use crate::error::{AppError, AppResult};
use crate::models::{RemoteId, RemoteShareRequest, RemoteSnapshot};
use crate::services::runtime::Runtime;

fn not_built() -> AppError {
    AppError::Unsupported("Not built yet".into())
}

impl Runtime {
    /// Marks the addresses of a fresh snapshot that LocalDeck published on that machine, and forgets
    /// those that are gone.
    pub(super) fn mark_own_addresses(&self, _snapshot: &mut RemoteSnapshot, _identity: &str) {}

    /// Returns the id of the new tunnel, or of the address for Serve and Funnel.
    pub fn share_remote_port(
        &self,
        _actor: Actor,
        _id: RemoteId,
        _request: RemoteShareRequest,
    ) -> AppResult<String> {
        Err(not_built())
    }

    /// Runs a named tunnel that is set up on the server.
    pub fn run_remote_tunnel(&self, _actor: Actor, _id: RemoteId, _tunnel: &str) -> AppResult<()> {
        Err(not_built())
    }

    /// Stops a tunnel or takes back an address that LocalDeck published there.
    pub fn stop_remote_tunnel(&self, _actor: Actor, _id: RemoteId, _tunnel: &str) -> AppResult<()> {
        Err(not_built())
    }

    /// An address of the last snapshot as a QR code: an SVG `data:` URL.
    pub fn remote_address_qr(&self, _id: RemoteId, _address: &str) -> AppResult<String> {
        Err(not_built())
    }
}
