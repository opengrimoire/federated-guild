//! What a person does with groups and invitations.

use guild_member::{Error, Invited};
use guild_protocol::{GroupId, ServerError};
use serde::Deserialize;

use crate::{App, Fault, Result};

/// What a person says about a new group.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewGroup {
    /// The address of the server.
    pub server: String,
    /// The name of the group.
    pub name: String,
    /// The name of the own organization, when it takes part itself.
    pub organization: Option<String>,
    /// The code that some servers ask for.
    pub code: Option<String>,
}

/// The server answers the same for an invitation that nobody made, a used one and one that the administrator took back.
fn invitation_fault(error: Error) -> Fault {
    match error {
        Error::Server(ServerError::NotFound) => Fault::UnknownInvitation,
        error => error.into(),
    }
}

impl App {
    /// Reads an invitation and asks its server about the group. Nothing is written.
    ///
    /// # Errors
    ///
    /// Fails when the text is not an invitation, or when the server does not know it.
    pub async fn read_invitation(&self, text: &str) -> Result<Invited> {
        let desk = self.desk().await?;
        desk.runtime.look(text).await.map_err(invitation_fault)
    }

    /// Accepts an invitation.
    ///
    /// # Errors
    ///
    /// Fails for the same reasons as [`App::read_invitation`].
    pub async fn join(&self, text: &str) -> Result<GroupId> {
        let desk = self.desk().await?;
        let joined = desk.runtime.join(text).await.map_err(invitation_fault);
        desk.changed().await;
        joined
    }

    /// Creates a group. This installation administers it.
    ///
    /// # Errors
    ///
    /// Fails when a name or the address is not valid, or when the server does not accept the group.
    pub async fn create_group(&self, group: NewGroup) -> Result<GroupId> {
        let NewGroup {
            server,
            name,
            organization,
            code,
        } = group;
        let desk = self.desk().await?;
        let created = desk
            .runtime
            .create_group(&server, &name, code, organization.as_deref())
            .await;
        desk.changed().await;
        Ok(created?)
    }

    /// Makes an invitation for one organization and returns its text, which is a secret for that organization.
    ///
    /// # Errors
    ///
    /// Fails when the name is not valid or already used, or when the group is full.
    pub async fn invite(&self, group: &GroupId, name: &str) -> Result<String> {
        let desk = self.desk().await?;
        let text = desk.runtime.invite(group, name).await;
        desk.changed().await;
        Ok(text?.to_string())
    }

    /// The text of an invitation that nobody used yet. The overview never has it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such invitation.
    pub async fn invitation(&self, group: &GroupId, name: &str) -> Result<String> {
        let groups = self.desk().await?.runtime.groups().await?;
        groups
            .into_iter()
            .filter(|known| known.id == *group)
            .flat_map(|known| known.invitations)
            .find(|invitation| invitation.name == name)
            .map(|invitation| invitation.text.to_string())
            .ok_or(Fault::Unknown)
    }
}
