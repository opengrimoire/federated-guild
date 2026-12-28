//! The core that answers the screens: the real one, or an example for images and tests.

use std::path::Path;

use guild_app::{
    About, Answer, App, DraftCheck, Fault, FileView, GroupId, Invited, NewGroup, NumbersPage,
    NumbersWords, Overview, Preferences, ProposalId, ResultPage, ResultWords, Setting, StudyDraft,
    StudyPage, Template,
};
use tokio::sync::watch;

#[cfg(any(test, feature = "scenes"))]
use crate::scenes::Example;

/// What answers the actions of the screens. The app that ships has only the real core.
pub enum Core {
    App(Box<App>),
    #[cfg(any(test, feature = "scenes"))]
    Example(Box<Example>),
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
    /// Begins a study from a template. The interface fills its texts.
    (async) start_draft(group: &GroupId, template: Template) -> Result<StudyDraft, Fault>;
    /// Looks for problems in a draft. Nothing leaves this computer.
    (async) check_draft(group: &GroupId, draft: &StudyDraft) -> Result<DraftCheck, Fault>;
    /// Proposes a study to the organizations of the group.
    (async) propose(group: &GroupId, draft: &StudyDraft) -> Result<ProposalId, Fault>;
    /// One study with everything that a person needs to decide.
    (async) study(id: &ProposalId) -> Result<StudyPage, Fault>;
    /// Opens a file for a study and suggests a connection. It takes the place of the file before.
    (async) open_file(study: &ProposalId, path: &Path) -> Result<FileView, Fault>;
    /// The file that is open now for a study.
    (async) file(study: &ProposalId) -> Option<FileView>;
    /// Applies one choice of the person about the open file.
    (async) answer(study: &ProposalId, revision: u32, answer: Answer) -> Result<FileView, Fault>;
    /// The numbers that would leave this computer, for the revision that the person sees.
    (async) planned_numbers(study: &ProposalId, revision: u32, page: usize) -> Result<NumbersPage, Fault>;
    /// Takes part in a study with the numbers of this revision of the open file.
    (async) approve(study: &ProposalId, revision: u32) -> Result<(), Fault>;
    /// Says no to a study.
    (async) decline(study: &ProposalId) -> Result<(), Fault>;
    /// Stops the help of this organization in a study.
    (async) stop(study: &ProposalId) -> Result<(), Fault>;
    /// Starts a study of a group that this computer administers.
    (async) start(study: &ProposalId) -> Result<(), Fault>;
    /// Withdraws a study of a group that this computer administers.
    (async) withdraw(study: &ProposalId) -> Result<(), Fault>;
    /// The result of a study beside the own numbers.
    (async) result(study: &ProposalId, page: usize) -> Result<ResultPage, Fault>;
    /// Writes the complete result of a study as a table.
    (async) export_result(study: &ProposalId, target: &Path, words: ResultWords) -> Result<(), Fault>;
    /// The numbers of a study that left this computer, some parts at a time.
    (async) sent_numbers(study: &ProposalId, page: usize) -> Result<NumbersPage, Fault>;
    /// Writes the numbers of a study that left this computer as a table.
    (async) export_numbers(study: &ProposalId, target: &Path, words: NumbersWords) -> Result<(), Fault>;
    /// Closes the data for good.
    (async) close();
}
