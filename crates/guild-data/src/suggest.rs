//! A first connection between the columns of a file and a study, from the names, the kind of the values and the categories.
//!
//! It works on this computer with a small dictionary. A suggestion decides nothing: the person sees it, and a choice between two equal columns stays open.

use std::collections::{BTreeMap, BTreeSet};

use guild_study::{Combine, Field, Segment, Study};

use crate::concepts::{self, TimeWord, tokens};
use crate::decimal::Mark;
use crate::file::{ColumnRef, DataFile};
use crate::grid::Cell;
use crate::mapping::{DateSource, FieldLink, Mapping, NumberSource, Saved, SegmentLink, TEXTS};
use crate::survey::{DateSurvey, NumberSurvey, cell_text};
use crate::units;

/// Rows that show the kind of a column.
const SAMPLE: usize = 2_000;
/// Of one hundred cells with content, how many must have the kind of the column.
const KIND: usize = 60;
/// The least score of a suggestion, of one hundred.
const LEAST: usize = 40;
/// A second column that is this near leaves the choice to the person.
const MARGIN: usize = 10;

/// A connection to look at, with the other columns that are possible.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Suggestion {
    /// The suggested connection. Something without a clear column stays empty.
    pub mapping: Mapping,
    /// The columns that fit each field and segment, the best one first.
    pub columns: BTreeMap<String, Vec<ColumnRef>>,
    /// The columns that have dates, the best one first.
    pub dates: Vec<ColumnRef>,
}

/// What a column looks like.
struct Profile {
    place: usize,
    words: Vec<String>,
    is_number: bool,
    is_date: bool,
    texts: Option<BTreeMap<String, usize>>,
}

impl Profile {
    fn new(file: &DataFile, rows: &[usize], place: usize) -> Self {
        let name = file.columns[place].name.as_deref().unwrap_or_default();
        let words = tokens(name);
        let filled = rows
            .iter()
            .filter(|&&row| !file.cell(row, place).is_empty())
            .count();
        let most = |count: usize| filled > 0 && count * 100 >= filled * KIND;
        let dates = DateSurvey::new(file, rows, place);
        let numbers = NumberSurvey::new(file, rows, place);
        let says_time = words.iter().any(|word| concepts::time_word(word).is_some());
        // An amount can look like the number of a day, so plain numbers need a name that says it.
        let are_numbers = rows
            .iter()
            .any(|&row| matches!(file.cell(row, place), Cell::Number(_)));
        let is_date = most(dates.dates) && (says_time || !(are_numbers || most(numbers.numbers)));
        let mut texts = Some(BTreeMap::new());
        for &row in rows {
            let Some(known) = &mut texts else { break };
            *known.entry(cell_text(file.cell(row, place))).or_default() += 1;
            if known.len() > TEXTS {
                texts = None;
            }
        }
        Self {
            place,
            is_number: !is_date && numbers.numbers > 0 && most(numbers.numbers + numbers.dashes),
            is_date,
            texts,
            words,
        }
    }

    fn says(&self, kind: TimeWord) -> bool {
        self.words
            .iter()
            .any(|word| concepts::time_word(word) == Some(kind))
    }
}

/// Suggests how to connect a file. The parts of `known` that mean the same in this file stay as the person confirmed them.
pub fn suggest(file: &DataFile, study: &Study, known: Option<&Saved>) -> Suggestion {
    let rows: Vec<usize> = file
        .rows()
        .filter(|&row| !file.is_blank(row))
        .take(SAMPLE)
        .collect();
    let profiles: Vec<Profile> = (0..file.columns.len())
        .map(|place| Profile::new(file, &rows, place))
        .collect();
    let mut suggestion = Suggestion {
        mapping: known
            .map(|known| still_there(file, study, known))
            .unwrap_or_default(),
        ..Suggestion::default()
    };
    dates(file, &profiles, &mut suggestion);
    let mut used = used_columns(file, &suggestion.mapping);
    fields(file, study, &profiles, &mut used, &mut suggestion);
    segments(file, study, &profiles, &used, &mut suggestion);
    suggestion
}

/// The categories of the texts of a column that have the name of a category. A person says where the others belong.
pub fn same_names(
    file: &DataFile,
    segment: &Segment,
    column: &ColumnRef,
) -> BTreeMap<String, Option<String>> {
    let mut found = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let Some(place) = file.column(column) else {
        return found;
    };
    for row in file.rows() {
        let text = cell_text(file.cell(row, place));
        if seen.len() <= TEXTS
            && seen.insert(text.clone())
            && let Some(level) = level(segment, &text)
        {
            found.insert(text, Some(level));
        }
    }
    found
}

/// The parts of a saved connection that are safe for another file.
fn still_there(file: &DataFile, study: &Study, known: &Saved) -> Mapping {
    let has = |column: &ColumnRef| known.shape.has_same(file, column);
    // Another study can have fewer categories.
    let has_level = |segment: &str, level: &str| {
        let segment = study.segment(segment);
        segment.is_some_and(|segment| segment.levels.iter().any(|known| known.id == level))
    };
    let mut mapping = known.mapping.clone();
    // These answers are about the rows of one file.
    (mapping.totals, mapping.equal_rows) = (None, None);
    mapping.date = mapping.date.filter(|date| date.columns().all(has));
    mapping.fields.retain(|id, link| match &mut link.source {
        NumberSource::Column { column, mark, .. } => {
            let place = file.column(column).filter(|_| has(column));
            if let Some(place) = place
                && mark.is_some()
            {
                let earlier = known.shape.fields.get(id).and_then(|field| field.doubtful);
                *mark = mark.filter(|_| has_same_doubt(file, place, earlier));
            }
            place.is_some()
        }
        NumberSource::Rows => true,
    });
    mapping.segments.retain(|id, link| match link {
        SegmentLink::Column { column, texts } => {
            texts.retain(|_, level| level.as_ref().is_none_or(|level| has_level(id, level)));
            has(column) && study.segment(id).is_some()
        }
        SegmentLink::Constant { level } => has_level(id, level),
    });
    // A filter stays even without its column: the rows that it left out would come back silently.
    mapping
}

/// Whether the numbers with two meanings of a column have the same mark as before. The answer for `1.234` says nothing about `1,234`.
fn has_same_doubt(file: &DataFile, place: usize, earlier: Option<Mark>) -> bool {
    let rows: Vec<usize> = file.rows().filter(|&row| !file.is_blank(row)).collect();
    let survey = NumberSurvey::new(file, &rows, place);
    survey.doubtful().is_none() || (survey.doubtful_mark() == earlier && earlier.is_some())
}

fn used_columns(file: &DataFile, mapping: &Mapping) -> BTreeSet<usize> {
    let dates = mapping.date.iter().flat_map(DateSource::columns);
    let fields = mapping
        .fields
        .values()
        .filter_map(|link| match &link.source {
            NumberSource::Column { column, .. } => Some(column),
            NumberSource::Rows => None,
        });
    dates
        .chain(fields)
        .filter_map(|column| file.column(column))
        .collect()
}

/// The best place, when no other one is as good.
fn clear_best(scores: &[(usize, usize)]) -> Option<usize> {
    let &(best, place) = scores.first()?;
    let second = scores.get(1).map_or(0, |&(score, _)| score);
    (best >= LEAST && best >= second + MARGIN).then_some(place)
}

/// The places with a score, the best first.
fn ranked(scores: impl Iterator<Item = (usize, usize)>) -> Vec<(usize, usize)> {
    let mut scores: Vec<_> = scores.filter(|&(score, _)| score > 0).collect();
    scores.sort_by_key(|&(score, place)| (std::cmp::Reverse(score), place));
    scores
}

fn dates(file: &DataFile, profiles: &[Profile], suggestion: &mut Suggestion) {
    let scores = ranked(
        profiles
            .iter()
            .filter(|profile| profile.is_date)
            .map(|profile| {
                let score = if profile.says(TimeWord::Date) {
                    // "Fecha" alone is better than "Fecha de registro".
                    100_usize
                        .saturating_sub(MARGIN * (profile.words.len() - 1))
                        .max(60)
                } else if profile.says(TimeWord::Day) || profile.says(TimeWord::Month) {
                    70
                } else {
                    50
                };
                (score, profile.place)
            }),
    );
    let column = |place: usize| file.columns[place].clone();
    suggestion.dates = scores.iter().map(|&(_, place)| column(place)).collect();
    if suggestion.mapping.date.is_some() {
        return;
    }
    if let Some(place) = clear_best(&scores) {
        suggestion.mapping.date = Some(DateSource::Column {
            column: column(place),
            order: None,
        });
        return;
    }
    if !scores.is_empty() {
        return;
    }
    let part = |kind| {
        let mut parts = profiles.iter().filter(|profile| profile.says(kind));
        let first = parts.next()?;
        parts.next().is_none().then(|| column(first.place))
    };
    if let (Some(year), Some(month)) = (part(TimeWord::Year), part(TimeWord::Month)) {
        suggestion.mapping.date = Some(DateSource::Parts {
            year,
            month,
            day: part(TimeWord::Day),
        });
    }
}

/// How well a name fits a field or a segment. The meaning helps, and the label decides.
fn name_score(words: &[String], label: &str, id: &str, meaning: &str) -> usize {
    let (label, id) = (tokens(label), tokens(id));
    // The unit has its own check.
    let without_units: Vec<String> = words
        .iter()
        .filter(|word| !units::is_unit_word(word))
        .cloned()
        .collect();
    let words = if without_units.is_empty() {
        words
    } else {
        &without_units
    };
    if concepts::equal(words, &label) || concepts::equal(words, &id) {
        return 100;
    }
    let name = concepts::likeness(words, &label).max(concepts::likeness(words, &id));
    let meaning = tokens(meaning);
    let explained = words
        .iter()
        .filter(|word| meaning.iter().any(|other| concepts::same(word, other)))
        .count();
    let explained = (explained * 100).checked_div(words.len()).unwrap_or(0);
    // Equal words in another order of importance never reach the score of an equal name.
    (name * 8 / 10 + explained * 3 / 10).min(90)
}

/// Whether a field asks how many rows there are, for example the number of sales in a list of sales.
fn counts_rows(field: &Field) -> bool {
    let words = tokens(&field.label);
    let asks_number = words.iter().any(|word| concepts::same(word, "number"));
    let things = ["transaction", "ticket", "sale", "order", "purchase"];
    let is_thing = |word: &String| things.iter().any(|thing| concepts::same(word, thing));
    field.combine == Combine::Sum && asks_number && words.iter().any(is_thing)
}

fn fields(
    file: &DataFile,
    study: &Study,
    profiles: &[Profile],
    used: &mut BTreeSet<usize>,
    suggestion: &mut Suggestion,
) {
    let mut open: Vec<(&Field, Vec<(usize, usize)>)> = Vec::new();
    for field in &study.fields {
        let numbers = profiles.iter().filter(|profile| profile.is_number);
        let scores = ranked(numbers.map(|profile| {
            let score = name_score(&profile.words, &field.label, &field.id, &field.meaning);
            (score, profile.place)
        }));
        let columns = scores.iter().map(|&(_, place)| file.columns[place].clone());
        suggestion
            .columns
            .insert(field.id.clone(), columns.collect());
        if !suggestion.mapping.fields.contains_key(&field.id) {
            open.push((field, scores));
        }
    }
    // The clearest names first. Then a column that is taken cannot confuse the others.
    open.sort_by_key(|(_, scores)| {
        std::cmp::Reverse(scores.first().copied().unwrap_or_default().0)
    });
    for (field, mut scores) in open {
        scores.retain(|(_, place)| !used.contains(place));
        let source = match clear_best(&scores) {
            Some(place) => {
                used.insert(place);
                NumberSource::column(file.columns[place].clone())
            }
            None if scores.is_empty() && counts_rows(field) => NumberSource::Rows,
            None => continue,
        };
        let link = FieldLink::new(field, source);
        suggestion.mapping.fields.insert(field.id.clone(), link);
    }
}

/// The category of a text, when exactly one has the same words.
fn level(segment: &Segment, text: &str) -> Option<String> {
    let words = tokens(text);
    let mut levels = segment.levels.iter().filter(|level| {
        concepts::equal(&words, &tokens(&level.label))
            || concepts::equal(&words, &tokens(&level.id))
    });
    let first = levels.next()?;
    levels.next().is_none().then(|| first.id.clone())
}

fn segments(
    file: &DataFile,
    study: &Study,
    profiles: &[Profile],
    used: &BTreeSet<usize>,
    suggestion: &mut Suggestion,
) {
    for segment in &study.segments {
        let scores = ranked(profiles.iter().filter_map(|profile| {
            let texts = profile.texts.as_ref()?;
            if used.contains(&profile.place) || profile.is_date {
                return None;
            }
            let rows: usize = texts.values().sum();
            let known = texts
                .iter()
                .filter(|(text, _)| level(segment, text).is_some());
            let known: usize = known.map(|(_, rows)| rows).sum();
            let share = (known * 100).checked_div(rows).unwrap_or(0);
            let name = name_score(&profile.words, &segment.label, &segment.id, "");
            Some(((name * 4 + share * 6) / 10, profile.place))
        }));
        let columns = scores.iter().map(|&(_, place)| file.columns[place].clone());
        suggestion
            .columns
            .insert(segment.id.clone(), columns.collect());
        let links = &mut suggestion.mapping.segments;
        if !links.contains_key(&segment.id)
            && let Some(place) = clear_best(&scores)
        {
            let link = SegmentLink::Column {
                column: file.columns[place].clone(),
                texts: BTreeMap::new(),
            };
            links.insert(segment.id.clone(), link);
        }
        // New texts get a category only when they have its name.
        if let Some(SegmentLink::Column { column, texts }) = links.get_mut(&segment.id) {
            let found = file
                .column(column)
                .and_then(|place| profiles.get(place)?.texts.as_ref());
            for text in found.into_iter().flat_map(BTreeMap::keys) {
                if !texts.contains_key(text)
                    && let Some(level) = level(segment, text)
                {
                    texts.insert(text.clone(), Some(level));
                }
            }
        }
    }
}
