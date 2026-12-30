//! One part of a result, ready for the screen: its averages, its chart and its table.

use std::cmp::Ordering;
use std::rc::Rc;

use gpui::SharedString;
use guild_app::{Most, Part, ResultLine, ResultPart};
use guild_study::{Field, Study};

use crate::format::{self, count, number, period, short_period};
use crate::parts::table::Cell;
use crate::texts::study::{no_data, with_unit};
use crate::texts::{Language, result as words};

const PERCENT: &str = "%";
/// How many times larger or smaller than the group a number is when its column is in doubt.
const FAR: f64 = 3.0;

/// One period of a chart. A period without a number is a gap.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    /// Complete name of the period.
    pub name: SharedString,
    /// Short name below the axis.
    pub short: SharedString,
    pub own: Option<f64>,
    pub group: Option<f64>,
    pub most: Option<Most>,
    /// How many organizations the group has here, or that they were too few.
    pub note: SharedString,
}

/// The averages of a part, without its unit: of the person and of the group over the periods where both have a number, or of the group alone when no period has both.
#[derive(Clone, Debug, PartialEq)]
pub struct Totals {
    pub group: SharedString,
    pub own: Option<OwnTotals>,
    /// Names the periods, and says in how many of them the difference has the same direction.
    pub over: SharedString,
}

/// The average of the person beside the one of the group.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnTotals {
    pub average: SharedString,
    pub difference: SharedString,
    /// The difference as a part of the average of the group, when it means something. For a percentage, what the difference counts.
    pub share: Option<SharedString>,
    /// The numbers are so far from each other that the column could mean something else.
    pub is_far: bool,
}

/// How many organizations the visible periods have.
#[derive(Clone, Debug, PartialEq)]
pub struct Organizations {
    /// The number alone, below the name of its column.
    pub count: SharedString,
    pub whole: SharedString,
}

/// One part of a result.
pub struct PartView {
    pub name: SharedString,
    pub unit: SharedString,
    pub group_name: SharedString,
    pub organizations: Option<Organizations>,
    pub totals: Option<Totals>,
    pub columns: Rc<[Column]>,
    /// Decimals of an average.
    pub decimals: usize,
    /// The periods with too few participants.
    pub hidden: Vec<String>,
    /// What the person must know about the part before they choose it.
    pub remark: Option<SharedString>,
}

/// The name of a part, for example "Food, spend per customer".
pub fn part_name(part: &Part, study: &Study) -> String {
    let field = study.field(&part.field).map(|field| field.label.as_str());
    let categories = part.categories.iter().map(String::as_str);
    categories.chain(field).collect::<Vec<_>>().join(", ")
}

/// The number of the group beside the one of the person. A study that only has the average of all rows uses that one.
fn average_of(line: &ResultLine) -> Option<f64> {
    let group = line.group?;
    Some(group.by_organization.or(group.all_rows)?.mean)
}

#[expect(clippy::cast_precision_loss, reason = "a part has few periods")]
fn mean(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = values.len() as f64;
    values.sum::<f64>() / count
}

/// The difference of two numbers as the person reads them, so a subtraction by hand gives the same.
fn difference_of(own: f64, group: f64, decimals: usize) -> f64 {
    format::shown(own, decimals) - format::shown(group, decimals)
}

fn direction(difference: f64) -> Ordering {
    difference.total_cmp(&0.0)
}

fn totals(language: Language, lines: &[ResultLine], field: &Field) -> Option<Totals> {
    let pair = |line: &ResultLine| Some((line.own?.average, average_of(line)?));
    let pairs: Vec<(f64, f64)> = lines.iter().filter_map(pair).collect();
    let unit = lines.first()?.period.unit();
    let decimals = format::average_decimals(field);
    if pairs.is_empty() {
        let group: Vec<f64> = lines.iter().filter_map(average_of).collect();
        return (!group.is_empty()).then(|| Totals {
            over: format!("{}.", words::of_group(language, unit, group.len())).into(),
            group: number(mean(group.into_iter()), decimals).into(),
            own: None,
        });
    }
    let own = mean(pairs.iter().map(|(own, _)| *own));
    let group = mean(pairs.iter().map(|(_, group)| *group));
    let difference = difference_of(own, group, decimals);
    let side = direction(difference);
    let same =
        |(own, group): &&(f64, f64)| direction(difference_of(*own, *group, decimals)) == side;
    let same = pairs.iter().filter(same).count();
    let is_all = same == pairs.len();
    let has_side = pairs.len() > 1 && same > 0;
    let over = words::over(language, unit, pairs.len());
    let over = match side {
        Ordering::Greater if has_side && is_all => words::higher_in_all(language, over),
        Ordering::Greater if has_side => words::higher_in(language, over, count(same)),
        Ordering::Less if has_side && is_all => words::lower_in_all(language, over),
        Ordering::Less if has_side => words::lower_in(language, over, count(same)),
        _ => format!("{over}."),
    };
    // A share needs a scale that starts at zero, and a share of a percentage confuses.
    let has_share = field.unit != PERCENT && field.min >= 0 && group > 0.0;
    let share = if field.unit == PERCENT {
        Some(words::points(language).to_owned())
    } else {
        has_share.then(|| {
            let share = (difference.abs() / group * 100.0).round();
            let text = number(share, 0);
            match direction(difference) {
                _ if share < 1.0 => words::same(language).to_owned(),
                Ordering::Less => words::less(language, text),
                _ => words::more(language, text),
            }
        })
    };
    Some(Totals {
        group: number(group, decimals).into(),
        own: Some(OwnTotals {
            average: number(own, decimals).into(),
            difference: format::difference(difference, decimals).into(),
            share: share.map(Into::into),
            is_far: has_share && (own >= group * FAR || own * FAR <= group),
        }),
        over: over.into(),
    })
}

/// The fewest and the most organizations of the visible periods.
fn organizations(language: Language, lines: &[ResultLine]) -> Option<Organizations> {
    let counts = || lines.iter().filter_map(|line| line.group);
    let least = counts().map(|group| group.organizations).min()?;
    let most = counts().map(|group| group.organizations).max()?;
    let (least_text, most_text) = (count(least), count(most));
    Some(if least == most {
        Organizations {
            whole: words::organizations(language, &least_text).into(),
            count: least_text.into(),
        }
    } else {
        Organizations {
            whole: words::organizations_from(language, &least_text, &most_text).into(),
            count: words::range(language, least_text, most_text).into(),
        }
    })
}

impl PartView {
    /// The part in one text for a screen reader, with the unit of each number.
    pub fn spoken(&self, language: Language) -> String {
        let with_unit = |value: &SharedString| with_unit(value, &self.unit);
        let totals = self.totals.as_ref();
        let own = totals.and_then(|totals| totals.own.as_ref());
        let average =
            own.map(|own| format!("{}: {}", words::you(language), with_unit(&own.average)));
        let group =
            totals.map(|totals| format!("{}: {}", self.group_name, with_unit(&totals.group)));
        let difference = own.map(|own| {
            let name = words::difference(language);
            match &own.share {
                // A difference of percentages counts percentage points.
                Some(points) if self.unit == PERCENT => {
                    format!("{name}: {} {points}", own.difference)
                }
                Some(share) => format!("{name}: {}, {share}", with_unit(&own.difference)),
                None => format!("{name}: {}", with_unit(&own.difference)),
            }
        });
        let organizations = self.organizations.as_ref();
        let organizations = organizations.map(|organizations| organizations.whole.to_string());
        let texts = [
            Some(self.name.to_string()),
            average,
            group,
            difference,
            organizations,
            self.remark.as_ref().map(ToString::to_string),
        ];
        texts.into_iter().flatten().collect::<Vec<_>>().join(". ")
    }

    /// Prepares one part, if the study has its field.
    pub fn new(language: Language, part: &ResultPart, study: &Study) -> Option<Self> {
        let field = study.field(&part.part.field)?;
        let lines = &part.lines;
        let has_averages = lines
            .iter()
            .filter_map(|line| line.group)
            .any(|group| group.by_organization.is_some());
        let column = |line: &ResultLine| Column {
            name: period(language, line.period).into(),
            short: short_period(language, line.period).into(),
            own: line.own.map(|own| own.average),
            group: average_of(line),
            most: line.group.and_then(|group| group.most),
            note: match line.group {
                Some(group) => words::organizations(language, count(group.organizations)).into(),
                None => words::too_few(language).into(),
            },
        };
        let hidden = lines.iter().filter(|line| line.group.is_none());
        let organizations = organizations(language, lines);
        let totals = totals(language, lines, field);
        let own = totals.as_ref().and_then(|totals| totals.own.as_ref());
        let remark = if organizations.is_none() {
            Some(words::too_few(language))
        } else {
            let is_far = own.is_some_and(|own| own.is_far);
            is_far.then(|| words::is_far(language))
        };
        Some(Self {
            remark: remark.map(Into::into),
            name: part_name(&part.part, study).into(),
            unit: field.unit.clone().into(),
            group_name: if has_averages {
                words::group(language)
            } else {
                words::all(language, study.row)
            }
            .into(),
            organizations,
            totals,
            columns: lines.iter().map(column).collect(),
            decimals: format::average_decimals(field),
            hidden: hidden.map(|line| period(language, line.period)).collect(),
        })
    }
}

/// The table below a chart, with the same numbers: the names of the columns, and one row for each period.
pub fn table(
    language: Language,
    part: &ResultPart,
    decimals: usize,
) -> (Vec<SharedString>, Vec<Vec<Cell>>) {
    let has_most = part
        .lines
        .iter()
        .any(|line| line.group.is_some_and(|group| group.most.is_some()));
    let heads = [
        words::column_period(language),
        words::you(language),
        words::column_group(language),
        words::difference(language),
    ];
    let most = [words::column_low(language), words::column_high(language)];
    let heads = heads
        .into_iter()
        .chain(most.into_iter().filter(|_| has_most))
        .chain([words::column_organizations(language)]);
    let row = |line: &ResultLine| {
        let own = line.own.map(|own| own.average);
        let mut row = vec![
            Cell::new(period(language, line.period)),
            match own {
                Some(own) => Cell::new(number(own, decimals)).own(),
                None => Cell::new(no_data(language)),
            },
        ];
        let Some((group, average)) = line.group.zip(average_of(line)) else {
            row.push(Cell::new(words::too_few(language)).note());
            return row;
        };
        row.push(Cell::new(number(average, decimals)));
        let difference = own.map(|own| difference_of(own, average, decimals));
        let difference = difference.map(|value| format::difference(value, decimals));
        row.push(Cell::new(difference.unwrap_or_default()));
        if has_most {
            let ends = group.most.map(|most| [most.low, most.high]);
            let ends = ends.map(|ends| ends.map(|end| number(end, decimals)));
            row.extend(ends.unwrap_or_default().map(Cell::new));
        }
        row.push(Cell::new(count(group.organizations)));
        row
    };
    (
        heads.map(SharedString::from).collect(),
        part.lines.iter().map(row).collect(),
    )
}

#[cfg(test)]
mod tests {
    use guild_app::{GroupNumbers, OwnNumbers, Spread};

    use super::*;
    use crate::scenes::Example;

    const ENGLISH: Language = Language::En;

    /// One month with the average of the person and the one of the group.
    fn line(own: Option<f64>, mean: Option<f64>) -> ResultLine {
        ResultLine {
            period: "2025-01".parse().unwrap(),
            group: mean.map(|mean| GroupNumbers {
                organizations: 6,
                rows: 60,
                all_rows: None,
                by_organization: Some(Spread {
                    mean,
                    deviation: Some(1.0),
                }),
                most: Some(Most {
                    low: mean - 1.0,
                    high: mean + 1.0,
                }),
            }),
            own: own.map(|average| OwnNumbers { rows: 10, average }),
        }
    }

    fn both(own: f64, mean: f64) -> ResultLine {
        line(Some(own), Some(mean))
    }

    fn part(lines: &[ResultLine]) -> ResultPart {
        ResultPart {
            part: Part {
                categories: vec!["Food".to_owned()],
                field: "spend".to_owned(),
            },
            lines: lines.to_vec(),
        }
    }

    fn view(lines: &[ResultLine], change: fn(&mut Field)) -> PartView {
        let mut study = Example::asked();
        study.fields.iter_mut().for_each(change);
        PartView::new(ENGLISH, &part(lines), &study).unwrap()
    }

    fn totals_of(lines: &[ResultLine]) -> Option<Totals> {
        view(lines, |_| ()).totals
    }

    fn own_of(view: &PartView) -> OwnTotals {
        view.totals.as_ref().unwrap().own.clone().unwrap()
    }

    fn cells(lines: &[ResultLine]) -> Vec<Vec<String>> {
        let (_, rows) = table(ENGLISH, &part(lines), 2);
        let texts = |row: Vec<Cell>| row.iter().map(|cell| cell.text().to_string()).collect();
        rows.into_iter().map(texts).collect()
    }

    #[test]
    fn the_position_counts_only_the_periods_where_both_have_a_number() {
        let lines = [
            both(50.0, 100.0),
            line(Some(900.0), None),
            line(None, Some(900.0)),
            both(70.0, 100.0),
        ];
        let expected = Totals {
            group: "100.00".into(),
            own: Some(OwnTotals {
                average: "60.00".into(),
                difference: "-40.00".into(),
                share: Some("40% less".into()),
                is_far: false,
            }),
            over: "Averages of the 2 months with both numbers: you are lower in all of them."
                .into(),
        };
        assert_eq!(totals_of(&lines), Some(expected));
        assert_eq!(totals_of(&[line(Some(50.0), None)]), None);
        assert_eq!(totals_of(&[]), None);
    }

    #[test]
    fn a_part_without_a_number_of_the_person_has_only_the_average_of_the_group() {
        let lines = [line(None, Some(50.0)), line(None, None)];
        let one = totals_of(&lines).unwrap();
        assert_eq!(one.own, None);
        assert_eq!(one.group, "50.00");
        assert_eq!(one.over, "From the only month with a number.");
        // The person has a number only where the group has none.
        let lines = [
            line(None, Some(50.0)),
            line(None, Some(70.0)),
            line(Some(900.0), None),
        ];
        let other = totals_of(&lines).unwrap();
        assert_eq!(other.own, None);
        assert_eq!(other.group, "60.00");
        assert_eq!(other.over, "Average of the 2 months with a number.");
    }

    #[test]
    fn a_screen_reader_says_a_part_with_the_unit_of_its_numbers() {
        let lines = [both(50.0, 100.0)];
        assert_eq!(
            view(&lines, |_| ()).spoken(ENGLISH),
            "Food, Gasto por cliente. You: 50.00 MXN. Average of the group: 100.00 MXN. Your difference: -50.00 MXN, 50% less. 6 organizations"
        );
        let percent = view(&lines, |field| field.unit = "%".to_owned());
        let said = percent.spoken(ENGLISH);
        let difference = "Your difference: -50.00 percentage points.";
        assert!(said.contains(difference), "{said}");
    }

    #[test]
    fn a_part_says_in_its_row_what_the_person_must_know_before_they_choose_it() {
        let remark = |lines: &[ResultLine]| {
            let view = view(lines, |_| ());
            let spoken = view.spoken(ENGLISH);
            if let Some(remark) = &view.remark {
                assert!(spoken.ends_with(&**remark), "{spoken}");
            }
            view.remark
        };
        // Only the person has numbers here, because the group is too small in every period.
        let alone = remark(&[line(Some(50.0), None)]);
        assert_eq!(alone, Some("Too few participants".into()));
        let far = remark(&[both(300.0, 100.0)]);
        assert_eq!(far, Some("Check this large difference".into()));
        assert_eq!(remark(&[both(90.0, 100.0)]), None);
    }

    #[test]
    fn the_page_says_in_how_many_periods_the_difference_has_the_same_direction() {
        let over = |lines: &[ResultLine]| totals_of(lines).unwrap().over;
        assert_eq!(
            over(&[both(50.0, 100.0), both(60.0, 100.0), both(110.0, 100.0)]),
            "Averages of the 3 months with both numbers: you are lower in 2 of them."
        );
        assert_eq!(
            over(&[both(50.0, 100.0)]),
            "From the only month with both numbers."
        );
        // The person sees the same number two times.
        assert_eq!(
            over(&[both(100.001, 100.0), both(100.0, 100.0)]),
            "Averages of the 2 months with both numbers."
        );
    }

    #[test]
    fn a_subtraction_by_hand_gives_the_same_difference() {
        let lines = [both(10.004, 8.006)];
        let totals = totals_of(&lines).unwrap();
        let own = totals.own.unwrap();
        assert_eq!(own.average, "10.00");
        assert_eq!(totals.group, "8.01");
        assert_eq!(own.difference, "+1.99");
        assert_eq!(cells(&lines)[0][3], "+1.99");
    }

    #[test]
    fn the_page_asks_to_check_the_column_when_the_numbers_are_very_far() {
        let is_far = |own, group| own_of(&view(&[both(own, group)], |_| ())).is_far;
        assert!(is_far(300.0, 100.0));
        assert!(!is_far(299.0, 100.0));
        assert!(is_far(33.0, 100.0));
        assert!(!is_far(34.0, 100.0));
        let percent = view(&[both(90.0, 10.0)], |field| field.unit = "%".to_owned());
        assert!(!own_of(&percent).is_far);
    }

    #[test]
    fn the_average_of_whole_numbers_has_one_decimal() {
        let view = view(&[both(12.34, 10.0)], |field| field.decimals = 0);
        let own = own_of(&view);
        assert_eq!(own.average, "12.3");
        assert_eq!(own.difference, "+2.3");
        assert_eq!(view.totals.unwrap().group, "10.0");
    }

    #[test]
    fn a_percentage_and_a_number_below_zero_have_no_share() {
        let lines = [both(12.0, 10.0)];
        let percent = own_of(&view(&lines, |field| field.unit = "%".to_owned()));
        assert_eq!(percent.difference, "+2.00");
        assert_eq!(percent.share, Some("percentage points".into()));
        let below = own_of(&view(&lines, |field| field.min = -5));
        assert_eq!(below.share, None);
        let same = own_of(&view(&[both(100.2, 100.0)], |_| ()));
        assert_eq!(same.share, Some("about the same".into()));
    }

    #[test]
    fn a_period_with_too_few_participants_has_a_name_and_never_a_count() {
        let lines = [line(Some(4.0), None), both(5.0, 6.0), line(None, None)];
        let view = view(&lines, |_| ());
        assert_eq!(view.hidden, ["January 2025", "January 2025"]);
        let organizations = view.organizations.unwrap();
        assert_eq!(organizations.whole, "6 organizations");
        assert_eq!(organizations.count, "6");
        assert_eq!(view.columns[0].group, None);
        assert_eq!(view.columns[0].most, None);
        assert_eq!(view.columns[0].note, "Too few participants");
        assert_eq!(
            cells(&lines),
            [
                vec!["January 2025", "4.00", "Too few participants"],
                vec!["January 2025", "5.00", "6.00", "-1.00", "5.00", "7.00", "6"],
                vec!["January 2025", "Not enough data", "Too few participants"],
            ]
        );
    }

    #[test]
    fn a_study_without_averages_of_organizations_uses_the_one_of_all_rows() {
        let mut only_rows = both(5.0, 6.0);
        let group = only_rows.group.as_mut().unwrap();
        (group.all_rows, group.by_organization, group.most) = (group.by_organization, None, None);
        let view = view(&[only_rows], |_| ());
        assert_eq!(view.group_name, "Average of all days");
        assert_eq!(view.columns[0].group, Some(6.0));
        let (heads, rows) = table(ENGLISH, &part(&[only_rows]), 2);
        assert_eq!((heads.len(), rows[0].len()), (5, 5));
    }
}
