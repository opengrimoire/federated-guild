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
    /// The numbers of all parts that leave at most. Every line of a table has its share in [`NumbersLine::numbers`].
    pub numbers: usize,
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
    /// Where most organizations are.
    pub most: Option<Most>,
}

/// One standard deviation of the averages of the organizations below their average, and one above it. It ends at the bounds of the field, because no average can be outside of them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Most {
    /// The lower end.
    pub low: f64,
    /// The higher end.
    pub high: f64,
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

/// The lowest and the highest number of a field, so that the charts have the same axis. The parts with own numbers have another one than the rest, because a person compares those first and a large number of another part would make them flat.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Range {
    /// The field.
    pub field: String,
    /// Whether it is for the parts where this organization has a number.
    pub has_own: bool,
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
    /// The axes of each field.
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

/// A number for the screen, in the unit of its field.
#[expect(
    clippy::cast_precision_loss,
    reason = "the screen rounds the number, and the export has the exact one"
)]
fn rounded(number: i128, decimals: u32) -> f64 {
    number as f64 / 10_f64.powi(decimals.cast_signed())
}

impl SumView {
    fn new(sums: &Sums, field: &Field) -> Self {
        let decimals = u32::from(field.decimals) + sums.more_decimals;
        Self {
            sum: rounded(sums.sum, decimals),
            squares: rounded(sums.squares, 2 * decimals),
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

impl ValuesView {
    /// The numbers that this organization adds to the second sum with data of its own: its rows and each sum that the study asks for, with its square.
    #[must_use]
    pub fn own(&self) -> usize {
        let sums = [self.all_rows, self.by_organization];
        if self.has_data {
            1 + 2 * sums.iter().flatten().count()
        } else {
            0
        }
    }
}

impl NumbersLine {
    /// The numbers of this period that say only whether the organization has data. The one of the first sum always leaves, and the second sum has one more.
    #[must_use]
    pub fn flags(&self) -> usize {
        1 + usize::from(self.values.is_some())
    }

    /// The numbers of this period that leave at most: the ones that say whether there is data, and the own numbers of the second sum.
    #[must_use]
    pub fn numbers(&self) -> usize {
        self.flags() + self.values.map_or(0, |values| values.own())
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
        let lines = parts.iter().flat_map(|part| &part.lines);
        Self {
            numbers: lines.map(NumbersLine::numbers).sum(),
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

impl GroupNumbers {
    fn new(cell: &CellResult, field: &Field) -> Self {
        let bound = |bound: i64| rounded(i128::from(bound), field.decimals.into());
        let most = cell.by_organization.and_then(|spread| {
            let deviation = spread.deviation?;
            Some(Most {
                low: (spread.mean - deviation).max(bound(field.min)),
                high: (spread.mean + deviation).min(bound(field.max)),
            })
        });
        Self {
            organizations: cell.organizations,
            rows: cell.rows,
            all_rows: cell.all_rows,
            by_organization: cell.by_organization,
            most,
        }
    }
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
    let fields = fields(study);
    let mut compared = Vec::new();
    for (period, levels) in (0..study.cell_count()).filter_map(|cell| study.cell_at(cell)) {
        for (measure, field) in fields.iter().enumerate() {
            let place = (period, levels.clone(), measure);
            let line = ResultLine {
                period,
                group: group.get(&place).map(|cell| GroupNumbers::new(cell, field)),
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
    let group = line.group.into_iter().flat_map(|group| {
        let mean = group.by_organization.or(group.all_rows);
        [
            mean.map(|spread| spread.mean),
            group.most.map(|most| most.low),
            group.most.map(|most| most.high),
        ]
    });
    group.flatten().chain(line.own.map(|own| own.average))
}

impl ResultPart {
    fn has_own(&self) -> bool {
        self.lines.iter().any(|line| line.own.is_some())
    }
}

impl ResultPage {
    pub(crate) fn new(study: &Study, result: &StudyResult, number: usize) -> Self {
        let cells = compare(study, result);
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
            let has_group = part.lines.iter().any(|line| line.group.is_some());
            (!part.has_own(), !has_group)
        });
        let mut ranges = Vec::new();
        for field in fields(study) {
            for has_own in [true, false] {
                let numbers = || {
                    let parts = parts
                        .iter()
                        .filter(|part| part.part.field == field.id && part.has_own() == has_own);
                    parts.flat_map(|part| &part.lines).flat_map(shown)
                };
                if let Some(first) = numbers().next() {
                    ranges.push(Range {
                        field: field.id.clone(),
                        has_own,
                        low: numbers().fold(first, f64::min),
                        high: numbers().fold(first, f64::max),
                    });
                }
            }
        }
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
    fn most_organizations_are_never_outside_of_the_bounds_of_the_field() {
        let study = samples::study();
        let mut cells = match samples::result(&study).group {
            Outcome::Benchmark(cells) => cells,
            Outcome::Regression(_) => panic!("the sample compares"),
        };
        let field = fields(&study)[0];
        let spread = |deviation| Spread {
            mean: 1.0,
            deviation: Some(deviation),
        };
        let cell = &mut cells[0];
        cell.by_organization = Some(spread(0.25));
        let most = GroupNumbers::new(cell, field).most.unwrap();
        assert_eq!((most.low, most.high), (0.75, 1.25));
        cell.by_organization = Some(spread(1e12));
        let most = GroupNumbers::new(cell, field).most.unwrap();
        assert_eq!(most.low, rounded(field.min.into(), field.decimals.into()));
        assert_eq!(most.high, rounded(field.max.into(), field.decimals.into()));
    }

    #[test]
    fn one_axis_fits_every_number_that_a_chart_shows() {
        let study = samples::study();
        let page = ResultPage::new(&study, &samples::result(&study), 0);
        let [range] = page.ranges.as_slice() else {
            panic!("one field has one axis");
        };
        assert!(range.has_own);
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
    fn the_parts_without_own_numbers_do_not_change_the_axis_of_the_others() {
        let study = samples::study();
        let mut result = samples::result(&study);
        let Some(Outcome::Benchmark(own)) = &mut result.own else {
            panic!("the sample compares");
        };
        // Only the crafts keep an own number, and the numbers of food are higher.
        own.retain(|cell| cell.levels == [1]);
        let page = ResultPage::new(&study, &result, 0);
        assert_eq!(
            names(page.parts.iter().map(|part| &part.part)),
            ["Crafts", "Food"]
        );
        let [own, others] = page.ranges.as_slice() else {
            panic!("each group of parts has its axis");
        };
        assert!(own.has_own && !others.has_own);
        assert!(own.high < others.high);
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

    /// A count that is too low would say that fewer numbers leave than the vectors of both sums carry about this organization.
    #[test]
    fn the_count_of_what_leaves_has_every_number_of_the_parts() {
        let study = samples::study();
        let own = &samples::tables(&study)[0];
        let cells = preview(&study, own).unwrap();
        let page = NumbersPage::new(&study, &cells, 0);
        // Both vectors: one number for each cell in the first one, and the second one has a number for the data, the rows and each sum with its square.
        let second = cells.iter().filter_map(|cell| cell.values);
        let with_data = second.clone().filter(|values| values.has_data);
        let sums = with_data.clone().map(|values| {
            2 * [values.all_rows, values.by_organization]
                .iter()
                .flatten()
                .count()
        });
        let expected = cells.len() + second.count() + with_data.count() + sums.sum::<usize>();
        assert_eq!(page.numbers, expected);
        // The page has all parts here, so the lines of its tables give the same count.
        assert_eq!(page.parts.len(), page.total);
        let lines = page.parts.iter().flat_map(|part| &part.lines);
        assert_eq!(lines.map(NumbersLine::numbers).sum::<usize>(), expected);
        // A line without data has only the two numbers that say so.
        let empty = page.parts[2].lines[0];
        assert_eq!((empty.flags(), empty.numbers()), (2, 2));
    }
}
