//! The core that answers the screens: the real one, or an example for images and tests.

use std::path::Path;

use guild_app::{About, App, Fault, GroupId, Invited, NewGroup, Overview, Preferences, Setting};
use tokio::sync::watch;

#[cfg(any(test, feature = "scenes"))]
use crate::scenes::Example;

/// What answers the actions of the screens. The app that ships has only the real core.
pub enum Core {
    App(Box<App>),
    #[cfg(any(test, feature = "scenes"))]
    Example(Example),
}

/// Both cores answer each action with the same types.
macro_rules! actions {
    ($(
        $(#[$comment:meta])*
        $(($wait:ident))? $name:ident($($argument:ident: $kind:ty),*) $(-> $answer:ty)?;
    )*) => {
        impl Core {
            $(
                $(#[$comment])*
                pub $($wait)? fn $name(&self $(, $argument: $kind)*) $(-> $answer)? {
                    match self {
                        Self::App(core) => answer!($($wait)? core.$name($($argument),*)),
                        #[cfg(any(test, feature = "scenes"))]
                        Self::Example(core) => answer!($($wait)? core.$name($($argument),*)),
                    }
                }
            )*
        }
    };
}

/// Waits for an answer that comes later.
macro_rules! answer {
    (async $answer:expr) => {
        $answer.await
    };
    ($answer:expr) => {
        $answer
    };
}

actions! {
    /// What this installation is.
    about() -> About;
    /// The choices of the person.
    preferences() -> Preferences;
    /// Saves one choice.
    save_setting(setting: Setting) -> Result<(), Fault>;
    /// Opens the data and follows its changes.
    (async) follow() -> Result<watch::Receiver<Overview>, Fault>;
    /// Asks the servers now.
    (async) look();
    /// Asks the server of an invitation what it is for. It writes nothing.
    (async) read_invitation(text: &str) -> Result<Invited, Fault>;
    /// Joins the group of an invitation.
    (async) join(text: &str) -> Result<GroupId, Fault>;
    /// Creates a group on a server.
    (async) create_group(group: NewGroup) -> Result<GroupId, Fault>;
    /// Invites an organization to a group that this computer administers, and gives the text for it.
    (async) invite(group: &GroupId, organization: &str) -> Result<String, Fault>;
    /// The text of an invitation that nobody used yet.
    (async) invitation(group: &GroupId, organization: &str) -> Result<String, Fault>;
    /// Writes an encrypted copy of the data and gives its key.
    (async) make_copy(target: &Path) -> Result<String, Fault>;
    /// Puts a copy in the place of the data.
    (async) restore(copy: &Path, key: &str) -> Result<(), Fault>;
    /// Closes the data for good.
    (async) close();
}
