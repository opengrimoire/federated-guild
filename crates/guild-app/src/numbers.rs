//! The numbers that leave or left this computer, and the ones that the group gets, in parts that a person can read.

use std::collections::BTreeMap;

use guild_compute::{CellNumbers, CellResult, CellValues, Outcome, Spread, Sums};
use guild_member::StudyResult;
use guild_study::{Analysis, Field, Period, Study};
use serde::Serialize;

/// Parts of one page.
pub const PART_COUNT: usize = 12;

/// What the numbers of one part are about: one measure in one combination of categories.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Part {
    /// The name of the category of each segment, in the order of the study.
    pub categories: Vec<String>,
    /// The identifier of the field.
    pub field: String,
}

/// Numbers in the unit of the field. They are rounded for the screen, and the exact ones are in the exported file.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SumView {
    /// The sum, or the own average.
    pub sum: f64,
    /// The sum of the squares, or the square of the own average.
    pub squares: f64,
}

/// The numbers of the second sum.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ValuesView {
    /// The 1 or 0 that says whether there is data.
    pub has_data: bool,
    /// The number of rows.
    pub rows: u64,
    /// The sum of the rows, when the study asks for it.
    pub all_rows: Option<SumView>,
    /// The own average, when the study asks for it.
    pub by_organization: Option<SumView>,
}

/// The numbers of one period.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct NumbersLine {
    /// The period.
    pub period: Period,
    /// The 1 or 0 of the first sum.
    pub has_data: bool,
    /// The numbers of the second sum. Without them, too few organizations had data and nothing more left.
    pub values: Option<ValuesView>,
}

/// One part with its periods.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NumbersPart {
    /// What it is about.
    pub part: Part,
    /// Whether this organization has data in it. Without data, only zeros leave.
    pub has_data: bool,
    /// Its periods.
    pub lines: Vec<NumbersLine>,
}

/// Some parts of the numbers. The ones with data come first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NumbersPage {
    /// The parts of this page.
    pub parts: Vec<NumbersPart>,
    /// All parts.
    pub total: usize,
    /// Parts with data.
    pub with_data: usize,
}

/// The numbers of the group in one period.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GroupNumbers {
    /// Organizations with data.
    pub organizations: u32,
    /// Rows of all of them.
    pub rows: u64,
    /// The average of all rows.
    pub all_rows: Option<Spread>,
    /// The average of the averages of the organizations.
    pub by_organization: Option<Spread>,
}

/// The numbers of this organization in one period. They never left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct OwnNumbers {
    /// Its rows.
    pub rows: u64,
    /// Its average.
    pub average: f64,
}

/// One period of a result.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ResultLine {
    /// The period.
    pub period: Period,
    /// The group, or nothing when too few organizations had data. The app never says how many had it.
    pub group: Option<GroupNumbers>,
    /// This organization, when it has data.
    pub own: Option<OwnNumbers>,
}

/// One part of a result.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ResultPart {
    /// What it is about.
    pub part: Part,
    /// Its periods.
    pub lines: Vec<ResultLine>,
}

/// The lowest and the highest number of a field, so that all charts have the same axis.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Range {
    /// The field.
    pub field: String,
    /// The lowest number.
    pub low: f64,
    /// The highest number.
    pub high: f64,
}

/// Some parts of a result. The ones with own data come first, and then the ones that show something of the group.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ResultPage {
    /// The parts of this page.
    pub parts: Vec<ResultPart>,
    /// All parts that show a number.
    pub total: usize,
    /// Parts without any number, because too few organizations had data.
    pub hidden: Vec<Part>,
    /// The axis of each field.
    pub ranges: Vec<Range>,
}

pub(crate) fn fields(study: &Study) -> Vec<&Field> {
    match &study.analysis {
        Analysis::Benchmark { measures } => measures
            .iter()
            .filter_map(|measure| study.field(&measure.field))
            .collect(),
        Analysis::Regression(_) => Vec::new(),
    }
}

pub(crate) fn part(study: &Study, levels: &[usize], field: &Field) -> Part {
    let segments = study.segments.iter().zip(levels);
    let label = |(segment, &level): (&guild_study::Segment, &usize)| {
        segment.levels.get(level).map(|level| level.label.clone())
    };
    Part {
        categories: segments.filter_map(label).collect(),
        field: field.id.clone(),
    }
}

/// Puts the numbers of cells in parts. The numbers of a part keep their order, from the first period.
fn by_part<'a, T>(
    study: &'a Study,
    numbers: &'a [T],
    place: impl Fn(&'a T) -> (usize, &'a [usize]),
) -> Vec<(&'a [usize], &'a Field, Vec<&'a T>)> {
    let mut found: BTreeMap<(usize, &[usize]), Vec<&T>> = BTreeMap::new();
    for number in numbers {
        found.entry(place(number)).or_default().push(number);
    }
    let fields = fields(study);
    let parts = found
        .into_iter()
        .filter_map(|((measure, levels), numbers)| Some((levels, *fields.get(measure)?, numbers)));
    parts.collect()
}

fn page<T>(parts: Vec<T>, page: usize) -> Vec<T> {
    let before = page.saturating_mul(PART_COUNT);
    parts.into_iter().skip(before).take(PART_COUNT).collect()
}

/// A number for the screen, in the unit of the field. `power` is 2 for a square.
#[expect(
    clippy::cast_precision_loss,
    reason = "the screen rounds the number, and the export has the exact one"
)]
fn rounded(number: i128, fraction_bits: u32, decimals: u8, power: i32) -> f64 {
    let bits = i32::try_from(fraction_bits).unwrap_or(i32::MAX);
    number as f64 / 2_f64.powi(bits) / 10_f64.powi(i32::from(decimals) * power)
}

impl SumView {
    fn new(sums: &Sums, field: &Field) -> Self {
        let bits = sums.fraction_bits;
        Self {
            sum: rounded(sums.sum, bits, field.decimals, 1),
            squares: rounded(sums.squares, 2 * bits, field.decimals, 2),
        }
    }
}

impl ValuesView {
    fn new(values: &CellValues, field: &Field) -> Self {
        let view = |sums: &Option<Sums>| sums.as_ref().map(|sums| SumView::new(sums, field));
        Self {
            has_data: values.has_data,
            rows: values.rows,
            all_rows: view(&values.all_rows),
            by_organization: view(&values.by_organization),
        }
    }
}

impl NumbersPage {
    pub(crate) fn new(study: &Study, cells: &[CellNumbers], number: usize) -> Self {
        let found = by_part(study, cells, |cell| (cell.measure, &cell.levels));
        let mut parts: Vec<NumbersPart> = found
            .into_iter()
            .map(|(levels, field, cells)| {
                let lines: Vec<NumbersLine> = cells
                    .into_iter()
                    .map(|cell| NumbersLine {
                        period: cell.period,
                        has_data: cell.has_data,
                        values: cell
                            .values
                            .as_ref()
                            .map(|values| ValuesView::new(values, field)),
                    })
                    .collect();
                NumbersPart {
                    part: part(study, levels, field),
                    has_data: lines.iter().any(|line| line.has_data),
                    lines,
                }
            })
            .collect();
        parts.sort_by_key(|part| !part.has_data);
        Self {
            total: parts.len(),
            with_data: parts.iter().filter(|part| part.has_data).count(),
            parts: page(parts, number),
        }
    }
}

/// One cell of a study with everything that this computer knows about it.
pub(crate) struct Compared {
    pub(crate) levels: Vec<usize>,
    pub(crate) measure: usize,
    pub(crate) line: ResultLine,
}

/// Puts the group and this organization side by side, for every cell of the study, also the hidden ones. There is nothing for a model.
pub(crate) fn compare(study: &Study, result: &StudyResult) -> Vec<Compared> {
    let cells = |outcome: Option<&Outcome>| -> BTreeMap<(Period, Vec<usize>, usize), CellResult> {
        let cells = match outcome {
            Some(Outcome::Benchmark(cells)) => cells.as_slice(),
            Some(Outcome::Regression(_)) | None => &[],
        };
        let keyed = cells.iter().map(|cell| {
            (
                (cell.period, cell.levels.clone(), cell.measure),
                cell.clone(),
            )
        });
        keyed.collect()
    };
    let (group, own) = (cells(Some(&result.group)), cells(result.own.as_ref()));
    let measures = fields(study).len();
    let mut compared = Vec::new();
    for (period, levels) in (0..study.cell_count()).filter_map(|cell| study.cell_at(cell)) {
        for measure in 0..measures {
            let place = (period, levels.clone(), measure);
            let line = ResultLine {
                period,
                group: group.get(&place).map(|cell| GroupNumbers {
                    organizations: cell.organizations,
                    rows: cell.rows,
                    all_rows: cell.all_rows,
                    by_organization: cell.by_organization,
                }),
                own: own.get(&place).and_then(|cell| {
                    Some(OwnNumbers {
                        rows: cell.rows,
                        average: cell.all_rows?.mean,
                    })
                }),
            };
            compared.push(Compared {
                levels: levels.clone(),
                measure,
                line,
            });
        }
    }
    compared
}

/// Every number that a chart of the line shows.
fn shown(line: &ResultLine) -> impl Iterator<Item = f64> {
    let spreads = line
        .group
        .into_iter()
        .flat_map(|group| [group.all_rows, group.by_organization])
        .flatten();
    let ends = spreads.flat_map(|spread| {
        let deviation = spread.deviation.unwrap_or(0.0);
        [spread.mean - deviation, spread.mean + deviation]
    });
    ends.chain(line.own.map(|own| own.average))
}

impl ResultPage {
    pub(crate) fn new(study: &Study, result: &StudyResult, number: usize) -> Self {
        let cells = compare(study, result);
        let mut ranges = Vec::new();
        for (measure, field) in fields(study).into_iter().enumerate() {
            let lines = cells.iter().filter(|cell| cell.measure == measure);
            let numbers = || lines.clone().flat_map(|cell| shown(&cell.line));
            if let Some(first) = numbers().next() {
                ranges.push(Range {
                    field: field.id.clone(),
                    low: numbers().fold(first, f64::min),
                    high: numbers().fold(first, f64::max),
                });
            }
        }
        let found = by_part(study, &cells, |cell| (cell.measure, &cell.levels));
        let mut parts = Vec::new();
        let mut hidden = Vec::new();
        for (levels, field, cells) in found {
            let part = part(study, levels, field);
            let lines: Vec<ResultLine> = cells.into_iter().map(|cell| cell.line).collect();
            if lines
                .iter()
                .all(|line| line.group.is_none() && line.own.is_none())
            {
                hidden.push(part);
            } else {
                parts.push(ResultPart { part, lines });
            }
        }
        // The person looks for the own numbers first, and then for what the group shows.
        parts.sort_by_key(|part| {
            let has_own = part.lines.iter().any(|line| line.own.is_some());
            let has_group = part.lines.iter().any(|line| line.group.is_some());
            (!has_own, !has_group)
        });
        Self {
            total: parts.len(),
            parts: page(parts, number),
            hidden,
            ranges,
        }
    }
}

#[cfg(test)]
mod tests {
    use guild_compute::preview;

    use super::*;
    use crate::samples;

    fn names<'a>(parts: impl Iterator<Item = &'a Part>) -> Vec<&'a str> {
        parts.map(|part| part.categories[0].as_str()).collect()
    }

    #[test]
    fn a_result_shows_the_own_parts_first_and_only_names_the_hidden_ones() {
        let study = samples::study();
        let page = ResultPage::new(&study, &samples::result(&study), 0);
        assert_eq!(
            names(page.parts.iter().map(|part| &part.part)),
            ["Food", "Crafts"]
        );
        assert_eq!(names(page.hidden.iter()), ["Clothing"]);
        assert_eq!(page.total, 2);

        let food = &page.parts[0].lines;
        assert_eq!(food[0].group.unwrap().organizations, 6);
        assert_eq!(food[0].own.unwrap().average, 101.0);
        // Four organizations are too few, and the line does not say how many they are.
        assert!(food[2].group.is_none() && food[2].own.is_some());
        let crafts = &page.parts[1].lines;
        assert!(crafts.iter().all(|line| line.group.is_none()));
        assert!(crafts[0].own.is_some() && crafts[1].own.is_none());
    }

    #[test]
    fn a_page_without_own_numbers_still_shows_the_group() {
        let study = samples::study();
        let result = StudyResult {
            own: None,
            ..samples::result(&study)
        };
        let page = ResultPage::new(&study, &result, 0);
        assert_eq!(names(page.parts.iter().map(|part| &part.part)), ["Food"]);
        assert_eq!(names(page.hidden.iter()), ["Crafts", "Clothing"]);
        let after = ResultPage::new(&study, &result, 1);
        assert_eq!((after.parts.len(), after.total), (0, 1));
    }

    #[test]
    fn one_axis_fits_every_number_that_a_chart_shows() {
        let study = samples::study();
        let page = ResultPage::new(&study, &samples::result(&study), 0);
        let [range] = page.ranges.as_slice() else {
            panic!("one field has one axis");
        };
        let lines = || page.parts.iter().flat_map(|part| &part.lines);
        assert!(
            lines()
                .flat_map(shown)
                .all(|it| (range.low..=range.high).contains(&it))
        );
        // The own crafts are the lowest number, and a deviation above the average is the highest one.
        assert_eq!(range.low, 51.5);
        assert!(
            range.high
                > lines()
                    .filter_map(|line| line.own)
                    .fold(0.0, |high, own| high.max(own.average))
        );
    }

    #[test]
    fn the_numbers_that_leave_have_the_unit_of_the_field() {
        let study = samples::study();
        let own = &samples::tables(&study)[0];
        let page = NumbersPage::new(&study, &preview(&study, own).unwrap(), 0);
        assert_eq!((page.total, page.with_data), (3, 2));
        assert_eq!(
            names(page.parts.iter().map(|part| &part.part)),
            ["Food", "Crafts", "Clothing"]
        );
        let january = page.parts[0].lines[0].values.unwrap();
        let one = SumView {
            sum: 101.0,
            squares: 10_201.0,
        };
        assert_eq!((january.has_data, january.rows), (true, 1));
        assert_eq!(january.all_rows, Some(one));
        assert_eq!(january.by_organization, Some(one));
        // A part without data sends only zeros.
        let empty = page.parts[2].lines[0].values.unwrap();
        assert_eq!((empty.has_data, empty.rows), (false, 0));
        assert_eq!(empty.all_rows.unwrap().sum, 0.0);
    }
}
