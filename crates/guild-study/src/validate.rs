//! The checks that a study passes before anybody can approve it.

use std::collections::BTreeSet;

use jiff::ToSpan;
use jiff::civil::Date;

use crate::{
    Analysis, FORMAT, Feature, Field, Measure, Period, Regression, RowUnit, Statistic, Study, Term,
    Transform,
};

/// Limits of the format. A server or a member rejects anything above them.
pub mod limits {
    /// Size of a complete study.
    pub const BYTES: usize = 256 * 1024;
    /// Characters of an identifier.
    pub const ID: usize = 40;
    /// Characters of a name.
    pub const LABEL: usize = 120;
    /// Characters of an explanation.
    pub const TEXT: usize = 1000;
    /// Fields.
    pub const FIELDS: usize = 40;
    /// Segments.
    pub const SEGMENTS: usize = 3;
    /// Categories of one segment.
    pub const LEVELS: usize = 60;
    /// Cells of a study.
    pub const CELLS: usize = 20_000;
    /// Digits after the decimal point.
    pub const DECIMALS: u8 = 6;
    /// Largest absolute bound. A web page can still show it exactly.
    pub const BOUND: i64 = 1_000_000_000_000_000;
    /// Rows of one organization.
    pub const ROWS: u32 = 50_000_000;
    /// Members of a group. The secure sum accepts no more.
    pub const GROUP: u32 = 100;
    /// Lowest minimum of organizations for each cell.
    pub const MIN_ORGANIZATIONS: u32 = 3;
    /// Lowest minimum of a comparison. It publishes a sum and a sum of squares, and an organization can have only one row in a cell. With fewer organizations, a member that knows its own value can solve the others.
    pub const MIN_ORGANIZATIONS_WITH_SPREAD: u32 = 5;
    /// Lowest minimum of rows when one row can be one customer.
    pub const MIN_RECORDS: u32 = 3;
    /// Months that must pass before a commercial number can be shared.
    pub const COMMERCIAL_DELAY_MONTHS: i32 = 3;
}

/// One reason why a study is not valid.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    /// The version is not the one of this program.
    #[error("unknown format {0}")]
    Format(u32),
    /// A text is empty, too long, or has characters that are not visible.
    #[error("the text of `{0}` is empty, too long or has hidden characters")]
    Text(String),
    /// An identifier has other characters than lowercase letters, digits and `_`.
    #[error("`{0}` is not a valid identifier")]
    Identifier(String),
    /// Two things have the same identifier.
    #[error("the identifier `{0}` appears twice")]
    Duplicate(String),
    /// A list has too few or too many elements.
    #[error("`{list}` has {count} elements, and it needs from {min} to {max}")]
    Count {
        /// Name of the list.
        list: String,
        /// Elements that it has.
        count: usize,
        /// Fewest accepted elements.
        min: usize,
        /// Most accepted elements.
        max: usize,
    },
    /// The periods have different lengths or the wrong order.
    #[error("the periods {first} and {last} do not form a range")]
    Periods {
        /// First period.
        first: Period,
        /// Last period.
        last: Period,
    },
    /// The bounds of a field are missing, reversed or too large.
    #[error("the bounds of `{0}` are reversed, equal or too large")]
    Bounds(String),
    /// Something names a field or segment that does not exist.
    #[error("`{0}` is not defined in the study")]
    Unknown(String),
    /// A field that nothing uses. An organization would connect it for no reason.
    #[error("nothing uses the field `{0}`")]
    Unused(String),
    /// A logarithm of a number that can be zero or less.
    #[error("`{0}` needs a positive lower bound for a logarithm")]
    Logarithm(String),
    /// The target explains itself.
    #[error("`{0}` is the target and also a feature")]
    TargetAsFeature(String),
    /// A model with a part that cannot be estimated, such as a season without a full year of training.
    #[error("the model cannot be estimated: {0}")]
    Model(&'static str),
    /// A disclosure rule is weaker than the lowest accepted value.
    #[error("the rule `{rule}` is {value}, and it needs from {min} to {max}")]
    Rule {
        /// Name of the rule.
        rule: &'static str,
        /// Its value.
        value: u32,
        /// Lowest accepted value.
        min: u32,
        /// Highest accepted value.
        max: u32,
    },
    /// A period that has not ended.
    #[error("the period {0} has not ended")]
    Future(Period),
    /// A commercial number that is too recent.
    #[error("`{0}` is a commercial number, and its last period is too recent")]
    TooRecent(String),
}

/// Characters that show nothing, or that change the order of the others.
fn is_hidden(character: char) -> bool {
    character.is_control()
        || matches!(character,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
            | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// Marks that stand on the character before them, such as an accent.
fn is_mark(character: char) -> bool {
    matches!(character,
        '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}'
        | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}')
}

/// A letter of a real language needs no more marks than this. A long row of them covers the lines around it.
const MARKS: usize = 2;

/// Whether a text for people is short and has visible characters only. Hidden ones can make two different texts look the same.
pub fn is_visible_text(text: &str, max: usize) -> bool {
    let mut marks = 0;
    let has_many_marks = text.chars().any(|character| {
        marks = if is_mark(character) { marks + 1 } else { 0 };
        marks > MARKS
    });
    !text.is_empty()
        && !has_many_marks
        && text.trim() == text
        && text.chars().count() <= max
        && !text.chars().any(is_hidden)
}

fn is_identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= limits::ID
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// Collects the problems of one study.
struct Checker<'a> {
    study: &'a Study,
    problems: Vec<Problem>,
}

impl Checker<'_> {
    fn require(&mut self, valid: bool, problem: impl FnOnce() -> Problem) {
        if !valid {
            self.problems.push(problem());
        }
    }

    fn text(&mut self, name: &str, text: &str, max: usize) {
        self.require(is_visible_text(text, max), || {
            Problem::Text(name.to_owned())
        });
    }

    fn count(&mut self, list: &str, count: usize, min: usize, max: usize) {
        self.require((min..=max).contains(&count), || Problem::Count {
            list: list.to_owned(),
            count,
            min,
            max,
        });
    }

    fn rule(&mut self, rule: &'static str, value: u32, min: u32, max: u32) {
        self.require((min..=max).contains(&value), || Problem::Rule {
            rule,
            value,
            min,
            max,
        });
    }

    fn identifiers<'b>(&mut self, ids: impl Iterator<Item = &'b str>) {
        let mut seen = BTreeSet::new();
        for id in ids {
            self.require(is_identifier(id), || {
                Problem::Identifier(id.chars().take(limits::ID).collect())
            });
            self.require(seen.insert(id), || Problem::Duplicate(id.to_owned()));
        }
    }

    fn definition(&mut self) {
        let study = self.study;
        self.require(study.format == FORMAT, || Problem::Format(study.format));
        self.text("title", &study.title, limits::LABEL);
        self.text("purpose", &study.purpose, limits::TEXT);
        let (first, last) = (study.first_period, study.last_period);
        self.require(first.unit() == last.unit() && first <= last, || {
            Problem::Periods { first, last }
        });

        self.count("fields", study.fields.len(), 1, limits::FIELDS);
        self.identifiers(study.fields.iter().map(|field| field.id.as_str()));
        for field in &study.fields {
            self.field(field);
        }

        self.count("segments", study.segments.len(), 0, limits::SEGMENTS);
        self.identifiers(study.segments.iter().map(|segment| segment.id.as_str()));
        for segment in &study.segments {
            self.text(&segment.id, &segment.label, limits::LABEL);
            self.count(&segment.id, segment.levels.len(), 2, limits::LEVELS);
            self.identifiers(segment.levels.iter().map(|level| level.id.as_str()));
            for level in &segment.levels {
                self.text(&level.id, &level.label, limits::LABEL);
            }
        }
        if first.unit() == last.unit() {
            self.count("cells", study.cell_count(), 1, limits::CELLS);
        }
    }

    fn field(&mut self, field: &Field) {
        self.text(&field.id, &field.label, limits::LABEL);
        self.text(&field.id, &field.meaning, limits::TEXT);
        self.text(&field.id, &field.unit, limits::LABEL);
        let range = -limits::BOUND..=limits::BOUND;
        let valid = field.min < field.max
            && range.contains(&field.min)
            && range.contains(&field.max)
            && field.decimals <= limits::DECIMALS;
        self.require(valid, || Problem::Bounds(field.id.clone()));
    }

    fn rules(&mut self) {
        let rules = &self.study.rules;
        let lowest = match &self.study.analysis {
            Analysis::Benchmark { .. } => limits::MIN_ORGANIZATIONS_WITH_SPREAD,
            Analysis::Regression(_) => limits::MIN_ORGANIZATIONS,
        };
        let min_rows = if self.study.row == RowUnit::Record {
            limits::MIN_RECORDS
        } else {
            1
        };
        self.rule(
            "min_organizations",
            rules.min_organizations,
            lowest,
            limits::GROUP,
        );
        self.rule("min_rows", rules.min_rows, min_rows, limits::ROWS);
        self.rule(
            "min_group",
            rules.min_group,
            rules.min_organizations,
            limits::GROUP,
        );
        self.rule("max_rows", rules.max_rows, rules.min_rows, limits::ROWS);
    }

    /// Checks a reference to a field and returns it.
    fn known_field(&mut self, id: &str) -> Option<&Field> {
        let field = self.study.field(id);
        self.require(field.is_some(), || {
            Problem::Unknown(id.chars().take(limits::ID).collect())
        });
        field
    }

    fn benchmark(&mut self, measures: &[Measure]) {
        self.count("measures", measures.len(), 1, limits::FIELDS);
        self.identifiers(measures.iter().map(|measure| measure.field.as_str()));
        for measure in measures {
            self.count(&measure.field, measure.statistics.len(), 1, 2);
            let kinds: BTreeSet<_> = measure
                .statistics
                .iter()
                .map(|statistic| match statistic {
                    Statistic::Rows => 0,
                    Statistic::Organizations => 1,
                })
                .collect();
            self.require(kinds.len() == measure.statistics.len(), || {
                Problem::Duplicate(measure.field.clone())
            });
            self.known_field(&measure.field);
        }
    }

    fn term(&mut self, term: &Term) {
        let positive = self
            .known_field(&term.field)
            .is_none_or(|field| field.min > 0);
        self.require(term.transform == Transform::None || positive, || {
            Problem::Logarithm(term.field.clone())
        });
    }

    fn regression(&mut self, model: &Regression) {
        self.term(&model.target);
        self.count("features", model.features.len(), 1, limits::FIELDS);
        let mut used = BTreeSet::new();
        for feature in &model.features {
            let name = match feature {
                Feature::Number(term) => {
                    self.term(term);
                    self.require(term.field != model.target.field, || {
                        Problem::TargetAsFeature(term.field.clone())
                    });
                    format!("field {}", term.field)
                }
                Feature::Season => "season".to_owned(),
                Feature::Segment { segment } => {
                    let known = self.study.segment(segment).is_some();
                    self.require(known, || {
                        Problem::Unknown(segment.chars().take(limits::ID).collect())
                    });
                    format!("segment {segment}")
                }
            };
            self.require(used.insert(name.clone()), || Problem::Duplicate(name));
        }
        for segment in &self.study.segments {
            let is_used = used.contains(&format!("segment {}", segment.id));
            self.require(is_used, || Problem::Unused(segment.id.clone()));
        }

        self.require(self.study.row != RowUnit::Record, || {
            Problem::Model(
                "its rows must be days, weeks or months, because a record can be one customer",
            )
        });
        let periods = self.study.period_count();
        let test = usize::try_from(model.test_periods).unwrap_or(usize::MAX);
        self.require(test >= 1 && test < periods, || {
            Problem::Model("the test periods must leave some periods for the training")
        });
        let per_year = usize::try_from(self.study.first_period.unit().per_year()).unwrap_or(1);
        let season = model.features.contains(&Feature::Season);
        self.require(!season || per_year > 1, || {
            Problem::Model("a season needs months or quarters")
        });
        self.require(!season || periods.saturating_sub(test) >= per_year, || {
            Problem::Model("a season needs one complete year of training")
        });
    }

    fn unused_fields(&mut self) {
        let used: BTreeSet<&str> = match &self.study.analysis {
            Analysis::Benchmark { measures } => measures
                .iter()
                .map(|measure| measure.field.as_str())
                .collect(),
            Analysis::Regression(model) => {
                let numbers = model.features.iter().filter_map(|feature| match feature {
                    Feature::Number(term) => Some(term.field.as_str()),
                    Feature::Season | Feature::Segment { .. } => None,
                });
                numbers.chain([model.target.field.as_str()]).collect()
            }
        };
        for field in &self.study.fields {
            self.require(used.contains(field.id.as_str()), || {
                Problem::Unused(field.id.clone())
            });
        }
    }
}

impl Study {
    /// Returns every reason why this study cannot be proposed. An empty list means that it is valid.
    pub fn problems(&self) -> Vec<Problem> {
        let mut checker = Checker {
            study: self,
            problems: Vec::new(),
        };
        checker.definition();
        checker.rules();
        match &self.analysis {
            Analysis::Benchmark { measures } => checker.benchmark(measures),
            Analysis::Regression(model) => checker.regression(model),
        }
        checker.unused_fields();
        checker.problems
    }

    /// Returns the periods and fields that are too recent on the given day. Each member checks this with its own clock.
    pub fn timing_problems(&self, today: Date) -> Vec<Problem> {
        let Some(end) = self.end_of_rows().filter(|&end| end <= today) else {
            return vec![Problem::Future(self.last_period)];
        };
        let too_recent = end
            .checked_add(limits::COMMERCIAL_DELAY_MONTHS.months())
            .map_or(true, |allowed| allowed > today);
        self.fields
            .iter()
            .filter(|field| field.commercial && too_recent)
            .map(|field| Problem::TooRecent(field.id.clone()))
            .collect()
    }

    /// The first day after the last row. A week belongs to the period of its first day, so it can end up to six days after that period.
    fn end_of_rows(&self) -> Option<Date> {
        let end = self.last_period.end()?;
        if self.row == RowUnit::Week {
            end.checked_add(6.days()).ok()
        } else {
            Some(end)
        }
    }
}
