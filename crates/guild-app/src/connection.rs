//! The file that a person connects with a study, until the approval.
//!
//! The core keeps the file and every choice. The interface sends one answer at a time with the revision that it saw, so an old window never approves something else than the person looked at.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::Ordering;

use guild_compute::{CellNumbers, Table, preview};
use guild_data::{
    Choices, ColumnRef, DataFile, DateSource, FieldLink, Filter, Finding, Format, Header, Keep,
    Mapping, Need, NumberSource, Prepared, ReadError, Report, Saved, SegmentLink, cell_text,
    connect, limits, same_names, suggest,
};
use guild_member::{Snapshot, StudyState, system_clock};
use guild_protocol::ProposalId;
use guild_study::Study;
use serde::{Deserialize, Serialize};

use crate::numbers::NumbersPage;
use crate::{App, Fault, Result};

/// Lines of the file that the person sees to check how it was read.
const FIRST_LINES: usize = 12;
/// Different contents of a column that help to recognize it.
const EXAMPLES: usize = 3;
/// Rows where the examples come from.
const EXAMPLE_ROWS: usize = 200;
/// Letters of a cell in a table that only shows the file.
const LETTERS: usize = 60;

/// One choice of the person about the file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Answer {
    /// How to read the file.
    Read {
        /// The choices. A choice that is empty is a guess of the program.
        choices: Choices,
    },
    /// The columns with the date.
    Date {
        /// The columns, or nothing to remove them.
        source: Option<DateSource>,
    },
    /// Where the numbers of a field come from.
    Field {
        /// The identifier of the field.
        field: String,
        /// The source, or nothing to remove it.
        source: Option<NumberSource>,
    },
    /// Where the categories of a segment come from.
    Segment {
        /// The identifier of the segment.
        segment: String,
        /// The source, or nothing to remove it. A column without texts gets the ones that have the name of a category.
        source: Option<SegmentLink>,
    },
    /// The rows to use.
    Filters {
        /// All filters.
        filters: Vec<Filter>,
    },
    /// What to do with the rows of totals.
    Totals {
        /// Whether they stay.
        keep: Keep,
    },
    /// What to do with equal rows.
    EqualRows {
        /// Whether they stay.
        keep: Keep,
    },
    /// The person looked at a finding and accepts it.
    Confirm {
        /// The finding, exactly as the person saw it.
        finding: Finding,
    },
}

/// A column of the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ColumnView {
    /// Its name and number.
    pub column: ColumnRef,
    /// Some of its contents.
    pub examples: Vec<String>,
}

/// A line of the file, before the program looks for its meaning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LineView {
    /// The number of the line.
    pub line: u32,
    /// Its cells.
    pub cells: Vec<String>,
}

/// A finding with the answer of the person.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FindingView {
    /// What the program found.
    pub finding: Finding,
    /// What the person has to do.
    pub need: Need,
    /// Whether the person accepted it.
    pub is_confirmed: bool,
}

/// The connection of a file as the person sees it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileView {
    /// The study.
    pub study: ProposalId,
    /// It changes with each answer and each file, and it never comes back.
    pub revision: u32,
    /// The name of the file.
    pub name: String,
    /// The kind of the file and how it was read.
    pub format: Format,
    /// The line with the names of the columns.
    pub header: Header,
    /// The columns.
    pub columns: Vec<ColumnView>,
    /// The first lines.
    pub lines: Vec<LineView>,
    /// The connection now.
    pub mapping: Mapping,
    /// Columns that fit each field and segment, from the best one.
    pub suggested: BTreeMap<String, Vec<ColumnRef>>,
    /// Columns that can have the date, from the best one.
    pub dates: Vec<ColumnRef>,
    /// What the program did with the rows.
    pub report: Report,
    /// What the person has to change, confirm or know, in this order.
    pub findings: Vec<FindingView>,
    /// Whether nothing is open, so that the person can look at the numbers and decide.
    pub is_ready: bool,
}

/// How the program understands the file with the choices until now.
struct Reading {
    mapping: Mapping,
    report: Report,
    findings: Vec<Finding>,
    ready: Option<Ready>,
}

/// A connection without open questions.
struct Ready {
    prepared: Prepared,
    /// What would leave this computer.
    numbers: Vec<CellNumbers>,
}

/// The file that a person connects now.
pub(crate) struct FileDraft {
    id: ProposalId,
    study: Study,
    known: Option<Saved>,
    name: String,
    bytes: Vec<u8>,
    file: DataFile,
    suggested: BTreeMap<String, Vec<ColumnRef>>,
    dates: Vec<ColumnRef>,
    confirmed: Vec<Finding>,
    reading: Reading,
    revision: u32,
}

impl Reading {
    fn new(
        file: &DataFile,
        study: &Study,
        mapping: Mapping,
        known: Option<&Saved>,
        confirmed: &[Finding],
    ) -> Result<Self> {
        let connection = connect(file, study, &mapping, known.map(|known| &known.shape));
        let (report, findings) = (connection.report().clone(), connection.findings().to_vec());
        // The findings that are still open are in the list above.
        let ready = match connection.confirm(confirmed) {
            Err(_) => None,
            Ok(prepared) => {
                let table =
                    Table::new(study, prepared.rows.clone()).map_err(|_| Fault::UnfitData)?;
                let numbers = preview(study, &table).map_err(guild_member::Error::from)?;
                Some(Ready { prepared, numbers })
            }
        };
        Ok(Self {
            mapping,
            report,
            findings,
            ready,
        })
    }
}

fn short_text(cell: guild_data::Cell<'_>) -> String {
    let text = cell_text(cell);
    match text.char_indices().nth(LETTERS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

impl FileDraft {
    pub(crate) fn open(
        id: ProposalId,
        study: Study,
        known: Option<Saved>,
        name: String,
        bytes: Vec<u8>,
        revision: u32,
    ) -> Result<Self> {
        let choices = known.as_ref().map(|known| known.mapping.choices.clone());
        let choices = choices.unwrap_or_default();
        let (file, choices) = match DataFile::open(&bytes, &choices) {
            // The earlier choices can be wrong for this file.
            Err(_) if choices != Choices::default() => {
                let choices = Choices::default();
                (DataFile::open(&bytes, &choices)?, choices)
            }
            opened => (opened?, choices),
        };
        let mut suggestion = suggest(&file, &study, known.as_ref());
        suggestion.mapping.choices = choices;
        let reading = Reading::new(&file, &study, suggestion.mapping, known.as_ref(), &[])?;
        Ok(Self {
            id,
            study,
            known,
            name,
            bytes,
            file,
            suggested: suggestion.columns,
            dates: suggestion.dates,
            confirmed: Vec::new(),
            reading,
            revision,
        })
    }

    pub(crate) fn is_for(&self, study: &ProposalId) -> bool {
        self.id == *study
    }

    /// What this draft would send, when the person saw exactly this revision of the file of this study and nothing is open.
    fn seen(&self, study: &ProposalId, revision: u32) -> Result<&Ready> {
        if self.id != *study || self.revision != revision {
            return Err(Fault::Changed);
        }
        self.reading.ready.as_ref().ok_or(Fault::Changed)
    }

    /// One page of the numbers that would leave this computer, before their protection.
    pub(crate) fn planned_numbers(
        &self,
        study: &ProposalId,
        revision: u32,
        page: usize,
    ) -> Result<NumbersPage> {
        let ready = self.seen(study, revision)?;
        Ok(NumbersPage::new(&self.study, &ready.numbers, page))
    }

    /// Applies one answer and takes the new revision. After an error, everything is as before.
    pub(crate) fn answer(&mut self, answer: Answer, revision: u32) -> Result<()> {
        self.apply(answer)?;
        self.revision = revision;
        Ok(())
    }

    fn apply(&mut self, answer: Answer) -> Result<()> {
        let mut mapping = self.reading.mapping.clone();
        let mut confirmed = self.confirmed.clone();
        match answer {
            Answer::Read { choices } => return self.read_again(choices),
            Answer::Date { source } => mapping.date = source,
            Answer::Field { field, source } => {
                let known = self.study.field(&field).ok_or(Fault::Unknown)?;
                match source {
                    Some(source) => {
                        let link = FieldLink::new(known, source);
                        mapping.fields.insert(field, link)
                    }
                    None => mapping.fields.remove(&field),
                };
            }
            Answer::Segment { segment, source } => {
                let known = self.study.segment(&segment).ok_or(Fault::Unknown)?;
                match source {
                    Some(mut link) => {
                        if let SegmentLink::Column { column, texts } = &mut link
                            && texts.is_empty()
                        {
                            *texts = same_names(&self.file, known, column);
                        }
                        mapping.segments.insert(segment, link)
                    }
                    None => mapping.segments.remove(&segment),
                };
            }
            Answer::Filters { filters } => mapping.filters = filters,
            Answer::Totals { keep } => mapping.totals = Some(keep),
            Answer::EqualRows { keep } => mapping.equal_rows = Some(keep),
            Answer::Confirm { finding } => {
                if !self.reading.findings.contains(&finding) {
                    return Err(Fault::Changed);
                }
                if !confirmed.contains(&finding) {
                    confirmed.push(finding);
                }
            }
        }
        self.reading = Reading::new(
            &self.file,
            &self.study,
            mapping,
            self.known.as_ref(),
            &confirmed,
        )?;
        self.confirmed = confirmed;
        Ok(())
    }

    fn read_again(&mut self, mut choices: Choices) -> Result<()> {
        let before = &self.reading.mapping.choices;
        let is_other_table = (&choices.sheet, choices.encoding, choices.delimiter)
            != (&before.sheet, before.encoding, before.delimiter);
        if is_other_table && choices.header == before.header {
            // The line of the names belongs to the other table.
            choices.header = None;
        }
        let file = DataFile::open(&self.bytes, &choices)?;
        let mut suggestion = suggest(&file, &self.study, self.known.as_ref());
        suggestion.mapping.choices = choices;
        // An accepted finding is about the table that the person saw.
        self.reading = Reading::new(
            &file,
            &self.study,
            suggestion.mapping,
            self.known.as_ref(),
            &[],
        )?;
        self.confirmed.clear();
        self.file = file;
        self.suggested = suggestion.columns;
        self.dates = suggestion.dates;
        Ok(())
    }

    pub(crate) fn view(&self) -> FileView {
        let columns = self.file.columns.iter().enumerate();
        let lines = self.file.preview(FIRST_LINES);
        let findings = self.reading.findings.iter();
        FileView {
            study: self.id,
            revision: self.revision,
            name: self.name.clone(),
            format: self.file.format.clone(),
            header: self.file.header,
            columns: columns
                .map(|(place, column)| ColumnView {
                    column: column.clone(),
                    examples: self.examples(place),
                })
                .collect(),
            lines: lines
                .map(|(line, cells)| LineView {
                    line,
                    cells: cells.map(short_text).collect(),
                })
                .collect(),
            mapping: self.reading.mapping.clone(),
            suggested: self.suggested.clone(),
            dates: self.dates.clone(),
            report: self.reading.report.clone(),
            findings: findings
                .map(|finding| FindingView {
                    finding: finding.clone(),
                    need: finding.need(),
                    is_confirmed: self.confirmed.contains(finding),
                })
                .collect(),
            is_ready: self.reading.ready.is_some(),
        }
    }

    fn examples(&self, place: usize) -> Vec<String> {
        let mut examples: Vec<String> = Vec::new();
        for row in self.file.rows().take(EXAMPLE_ROWS) {
            let text = short_text(self.file.cell(row, place));
            if !text.is_empty() && !examples.contains(&text) {
                examples.push(text);
            }
            if examples.len() == EXAMPLES {
                break;
            }
        }
        examples
    }
}

/// Reads a file of the person, but never more than the limit.
///
/// Only an ordinary file is read. A pipe or a device with the name of a file would make the program wait without end.
pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    let is_file = std::fs::metadata(path)
        .map_err(|_| Fault::FileAccess)?
        .is_file();
    if !is_file {
        return Err(Fault::FileAccess);
    }
    let file = std::fs::File::open(path).map_err(|_| Fault::FileAccess)?;
    let mut bytes = Vec::new();
    file.take(limits::FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Fault::FileAccess)?;
    if bytes.len() > limits::FILE {
        return Err(ReadError::TooLarge.into());
    }
    Ok(bytes)
}

fn field_ids(study: &Study) -> BTreeSet<String> {
    study.fields.iter().map(|field| field.id.clone()).collect()
}

/// Runs long work outside of the threads that answer the interface.
async fn heavy<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or(Err(Fault::FileAccess))
}

impl App {
    fn next_revision(&self) -> u32 {
        self.revision.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Opens a file for a study and suggests a connection. It takes the place of the file before.
    ///
    /// # Errors
    ///
    /// Fails when the study does not wait for a decision, or when the file cannot be read as a table. Then the file before stays.
    pub async fn open_file(&self, study: &ProposalId, path: &Path) -> Result<FileView> {
        let mut place = self.file.lock().await;
        let runtime = &self.desk().await?.runtime;
        let studies = runtime.studies().await?;
        let found = studies.into_iter().find(|known| known.id == *study);
        let found = found.ok_or(Fault::Unknown)?;
        let is_open = matches!(
            found.state,
            Some(StudyState::Proposed | StudyState::Declined)
        );
        if !is_open || system_clock()() >= found.approval_end {
            return Err(Fault::Changed);
        }
        let content = found.content;
        let kept = runtime
            .connection(&found.group, &field_ids(&content))
            .await?;
        // A connection of another version only means that the person begins again.
        let known = kept.and_then(|kept| Saved::from_json(std::str::from_utf8(&kept).ok()?).ok());
        let name = path.file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        let (id, path, revision) = (*study, path.to_owned(), self.next_revision());
        let (draft, view) = heavy(move || {
            let draft = FileDraft::open(id, content, known, name, read_file(&path)?, revision)?;
            let view = draft.view();
            Ok((draft, view))
        })
        .await?;
        *place = Some(draft);
        Ok(view)
    }

    /// The file that is open now for a study.
    pub async fn file(&self, study: &ProposalId) -> Option<FileView> {
        let place = self.file.lock().await;
        let draft = place.as_ref().filter(|draft| draft.id == *study);
        draft.map(FileDraft::view)
    }

    /// Applies one choice of the person.
    ///
    /// # Errors
    ///
    /// Fails when the person saw another revision, or when the choice does not fit the file. Then nothing changes.
    pub async fn answer(
        &self,
        study: &ProposalId,
        revision: u32,
        answer: Answer,
    ) -> Result<FileView> {
        let mut place = self.file.lock().await;
        let is_same = |draft: &mut FileDraft| draft.id == *study && draft.revision == revision;
        let mut draft = place.take_if(is_same).ok_or(Fault::Changed)?;
        let next = self.next_revision();
        let (draft, view) = heavy(move || {
            // An answer changes the draft only at its end. So the draft is still good after a fault in a file that nobody expected, and the person keeps it.
            let work = AssertUnwindSafe(|| draft.answer(answer, next));
            let answered = catch_unwind(work).unwrap_or(Err(Fault::UnfitData));
            let view = draft.view();
            Ok((draft, answered.map(|()| view)))
        })
        .await?;
        *place = Some(draft);
        view
    }

    /// The numbers that would leave this computer, before their protection.
    ///
    /// # Errors
    ///
    /// Fails when the person saw another revision, or when the connection has open questions.
    pub async fn planned_numbers(
        &self,
        study: &ProposalId,
        revision: u32,
        page: usize,
    ) -> Result<NumbersPage> {
        let place = self.file.lock().await;
        let draft = place.as_ref().ok_or(Fault::Changed)?;
        draft.planned_numbers(study, revision, page)
    }

    /// Forgets the open file.
    pub async fn close_file(&self) {
        *self.file.lock().await = None;
    }

    /// Takes part in a study with the numbers of the open file, exactly as the person saw them.
    ///
    /// # Errors
    ///
    /// Fails when the person saw another revision, when the connection has open questions, or when the study does not accept the numbers. Then the file stays open.
    pub async fn approve(&self, study: &ProposalId, revision: u32) -> Result<()> {
        let mut place = self.file.lock().await;
        let draft = place.as_ref().ok_or(Fault::Changed)?;
        let ready = draft.seen(study, revision)?;
        let snapshot = Snapshot {
            sources: ready.prepared.sources.clone(),
            rows: ready.prepared.rows.clone(),
        };
        let saved = ready.prepared.saved.to_json();
        let fields = field_ids(&draft.study);
        let desk = self.desk().await?;
        let runtime = &desk.runtime;
        runtime.approve(study, &snapshot).await?;
        *place = None;
        drop(place);
        // The approval is done. Without the kept connection, the person only begins again with the next file.
        if let Ok(saved) = saved
            && let Ok(studies) = runtime.studies().await
            && let Some(found) = studies.iter().find(|known| known.id == *study)
        {
            let _ = runtime
                .keep_connection(&found.group, &fields, saved.as_bytes())
                .await;
        }
        desk.changed().await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;

    /// The first row has no department.
    const UNKNOWN: &str = "Date,Department,Spend\n2025-01-10,Bakery,101.00\n2025-02-10,Food,99.00\n2025-03-10,Food,98.00\n";

    fn texts(view: &FileView) -> Option<usize> {
        view.findings.iter().find_map(|open| match &open.finding {
            Finding::UnknownTexts { count, .. } => Some(*count),
            _ => None,
        })
    }

    /// A pipe with the name of a table has no end, and a device has no size. Neither is opened.
    #[cfg(unix)]
    #[test]
    fn attack_the_reader_with_a_pipe_and_a_device_in_place_of_a_file() {
        let place = crate::testing::Folder::new();
        let pipe = place.0.join("table.csv");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.is_ok_and(|status| status.success()));
        for path in [pipe.as_path(), Path::new("/dev/zero"), place.0.as_path()] {
            assert!(matches!(read_file(path), Err(Fault::FileAccess)));
        }
        let file = place.0.join("real.csv");
        std::fs::write(&file, b"a,b\n").unwrap();
        assert_eq!(read_file(&file).unwrap(), b"a,b\n");
    }

    #[test]
    fn a_clear_file_is_ready_at_once() {
        let view = samples::draft(samples::FILE).view();
        assert!(view.is_ready, "{:?}", view.findings);
        assert_eq!((view.revision, view.report.used), (1, 4));
        assert_eq!(view.columns[1].examples, ["Food", "Crafts"]);
        assert_eq!(view.lines[0].cells, ["Date", "Department", "Spend"]);
    }

    #[test]
    fn an_answer_changes_the_revision_and_can_finish_the_connection() {
        const NEXT: u32 = 7;
        let mut draft = samples::draft(UNKNOWN);
        let view = draft.view();
        assert!(!view.is_ready);
        assert_eq!(texts(&view), Some(1));
        let Some(SegmentLink::Column { column, mut texts }) =
            view.mapping.segments.get("department").cloned()
        else {
            panic!("the names of the column suggest it");
        };
        texts.insert("Bakery".to_owned(), Some("food".to_owned()));
        let answer = Answer::Segment {
            segment: "department".to_owned(),
            source: Some(SegmentLink::Column { column, texts }),
        };
        draft.answer(answer, NEXT).unwrap();
        let view = draft.view();
        assert_eq!(view.revision, NEXT);
        assert!(view.is_ready, "{:?}", view.findings);
    }

    #[test]
    fn a_choice_that_does_not_fit_changes_nothing() {
        let mut draft = samples::draft(samples::FILE);
        let before = draft.view();
        let unknown = Answer::Field {
            field: "price".to_owned(),
            source: None,
        };
        assert_eq!(draft.answer(unknown, 2), Err(Fault::Unknown));
        let other = Answer::Confirm {
            finding: Finding::NoDate,
        };
        assert_eq!(draft.answer(other, 2), Err(Fault::Changed));
        assert_eq!(draft.view(), before);
    }

    #[test]
    fn an_accepted_finding_does_not_stay_accepted_for_another_table() {
        let mut draft = samples::draft(&format!("{}2025-01-12,Food,30000\n", samples::FILE));
        let view = draft.view();
        let open = view.findings.iter().find(|open| open.need == Need::Confirm);
        let finding = open.unwrap().finding.clone();
        draft.answer(Answer::Confirm { finding }, 2).unwrap();
        assert!(draft.view().is_ready);
        let choices = Choices {
            header: Some(Header::Line { line: 1 }),
            ..Choices::default()
        };
        draft.answer(Answer::Read { choices }, 3).unwrap();
        let view = draft.view();
        assert!(!view.is_ready && view.findings.iter().all(|open| !open.is_confirmed));
    }

    #[test]
    fn a_long_cell_is_cut_between_letters() {
        let text = "ñ".repeat(LETTERS + 1);
        let cut = short_text(guild_data::Cell::Text(&text));
        assert_eq!(cut.chars().count(), LETTERS + 1);
        assert!(cut.ends_with('…'));
    }
}
