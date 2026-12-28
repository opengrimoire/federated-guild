//! Real readings of invented files, for an interface that shows examples without the data of an installation.

use std::path::Path;

use guild_protocol::ProposalId;
use guild_study::Study;
use jiff::civil::Date;

use crate::connection::{Answer, FileDraft, FileView, read_file};
use crate::{DraftCheck, Fault, NumbersPage, Result, StudyDraft, Template};

/// A file that an example connects with a study. The program reads it as it reads the file of a person.
pub struct OpenFile {
    draft: FileDraft,
    revision: u32,
}

impl OpenFile {
    /// Reads the bytes of a file and suggests a connection. The revision must be larger than each one before, as in the app.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read as a table.
    pub fn open(
        study: ProposalId,
        content: Study,
        name: &str,
        bytes: Vec<u8>,
        revision: u32,
    ) -> Result<Self> {
        let draft = FileDraft::open(study, content, None, name.to_owned(), bytes, revision)?;
        Ok(Self { draft, revision })
    }

    /// Reads a file from the disk, with the limits of the app.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read as a table.
    pub fn read(study: ProposalId, content: Study, path: &Path, revision: u32) -> Result<Self> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        Self::open(study, content, &name, read_file(path)?, revision)
    }

    /// Whether the file is for this study.
    pub fn is_for(&self, study: &ProposalId) -> bool {
        self.draft.is_for(study)
    }

    /// Applies one choice of the person, and takes the next revision.
    ///
    /// # Errors
    ///
    /// Fails when the person saw another revision, or when the choice does not fit the file. Then nothing changes.
    pub fn answer(&mut self, revision: u32, answer: Answer, next: u32) -> Result<FileView> {
        if revision != self.revision {
            return Err(Fault::Changed);
        }
        self.draft.answer(answer, next)?;
        self.revision = next;
        Ok(self.view())
    }

    /// The connection as the person sees it.
    pub fn view(&self) -> FileView {
        self.draft.view()
    }

    /// One page of the numbers that would leave this computer.
    ///
    /// # Errors
    ///
    /// Fails for another study or another revision, and when the connection has open questions.
    pub fn planned_numbers(
        &self,
        study: &ProposalId,
        revision: u32,
        page: usize,
    ) -> Result<NumbersPage> {
        self.draft.planned_numbers(study, revision, page)
    }
}

/// Begins a study from a template as the app does, for a group with this many organizations.
pub fn start_draft(template: Template, members: u32, today: Date) -> StudyDraft {
    StudyDraft::example(template, members, today)
}

/// Looks for the problems of a draft as the app does. It knows no earlier study of the group, so it refuses nothing for them.
pub fn check_draft(draft: &StudyDraft, members: u32, today: Date) -> DraftCheck {
    draft.example_check(members, today)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;

    #[test]
    fn an_example_reads_a_file_as_the_app_does() {
        let id = ProposalId([1; 32]);
        let bytes = samples::FILE.as_bytes().to_vec();
        let mut file = OpenFile::open(id, samples::study(), "sales.csv", bytes, 1).unwrap();
        assert_eq!(file.view(), samples::draft(samples::FILE).view());
        let keep = guild_data::Keep::Keep;
        let old = file.answer(7, Answer::Totals { keep }, 2);
        assert_eq!(old.unwrap_err(), Fault::Changed, "another revision");
        let view = file.answer(1, Answer::Totals { keep }, 4).unwrap();
        assert_eq!((view.revision, view.mapping.totals), (4, Some(keep)));
        assert!(file.is_for(&id));
    }

    #[test]
    fn only_the_revision_that_the_person_saw_has_numbers_to_send() {
        let id = ProposalId([1; 32]);
        let bytes = samples::FILE.as_bytes().to_vec();
        let mut file = OpenFile::open(id, samples::study(), "sales.csv", bytes, 1).unwrap();
        assert!(file.planned_numbers(&id, 1, 0).unwrap().total > 0);
        let other = ProposalId([2; 32]);
        let refused = file.planned_numbers(&other, 1, 0);
        assert_eq!(refused.unwrap_err(), Fault::Changed, "another study");
        let keep = guild_data::Keep::Keep;
        file.answer(1, Answer::Totals { keep }, 4).unwrap();
        let refused = file.planned_numbers(&id, 1, 0);
        assert_eq!(refused.unwrap_err(), Fault::Changed, "an old revision");
        assert!(file.planned_numbers(&id, 4, 0).is_ok());
    }

    #[test]
    fn an_example_writes_a_study_as_the_app_does() {
        let today = jiff::civil::date(2026, 3, 10);
        let mut draft = start_draft(Template::Income, 20, today);
        assert_eq!(draft.min_group, 15);
        let empty = check_draft(&draft, 20, today).problems;
        assert!(
            empty
                .iter()
                .any(|problem| problem.spot == crate::Spot::Title)
        );
        draft.title = "How much do we sell?".to_owned();
        let named = check_draft(&draft, 20, today).problems;
        assert!(
            named
                .iter()
                .all(|problem| problem.spot != crate::Spot::Title)
        );
    }
}
