//! The three scenarios of `docs/scenarios.md`.

use guild_compute::{ComputeError, Table, TableError};
use guild_data::{Amount, Record, rows};
use guild_study::{
    Analysis, Combine, FORMAT, Feature, Field, Level, Measure, Penalty, Period, PeriodUnit,
    Regression, RowUnit, Rules, Segment, Statistic, Study, Term, Transform,
};
use jiff::ToSpan;
use jiff::civil::{Date, Weekday, date};

use crate::Random;

/// Every scenario starts here, so that all its periods are in the past.
const FIRST_YEAR: i16 = 2022;
/// Smallest group with difficult organizations.
const GROUP_WITH_DIFFICULTIES: usize = 5;
const LARGE: f64 = 20.0;
const SPARSE: f64 = 0.6;
const GAPS: f64 = 0.1;
/// How much of the noise and of the price stays from one week to the next.
const NOISE_MEMORY: f64 = 0.3;
const PRICE_MEMORY: f64 = 0.8;
const PRICE_DEVIATION: f64 = 0.10;
const EVENT_CHANCE: f64 = 0.15;
const DAYS: usize = 7;

/// One of the three groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// Hotels, restaurants and tours of one region.
    Region,
    /// Independent shops with several branches.
    Shops,
    /// Municipal offices that compare a public service.
    Offices,
}

/// What makes an organization difficult.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    /// Nothing.
    None,
    /// It is much larger than the others.
    Large,
    /// It has only a part of the rows.
    Sparse,
    /// Some of its values are missing.
    Gaps,
}

/// The planted effects on the logarithm of the income of one week.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects {
    /// The effect of each month.
    pub season: [f64; 12],
    /// The effect of the logarithm of the price.
    pub price: f64,
    /// The effect of one holiday.
    pub holiday: f64,
    /// The effect of one day with an event.
    pub event: f64,
}

/// One line of the file of an organization.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The day.
    pub date: Date,
    /// The branch, from zero.
    pub branch: usize,
    /// The category, from zero.
    pub category: usize,
    /// One value for each column of [`Scenario::columns`].
    pub values: Vec<Option<f64>>,
}

/// One synthetic organization.
#[derive(Clone, Debug, PartialEq)]
pub struct Organization {
    /// What makes it difficult.
    pub difficulty: Difficulty,
    /// Its planted effects. The offices have none.
    pub effects: Option<Effects>,
    /// Its file.
    pub lines: Vec<Line>,
}

/// What to generate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    /// The group.
    pub scenario: Scenario,
    /// The same seed gives the same organizations.
    pub seed: u64,
    /// How many organizations take part.
    pub organizations: usize,
    /// How many months each file has.
    pub months: u32,
    /// How different the effects are, from 0 (equal) to 1 (nothing in common).
    pub difference: f64,
}

struct Sizes {
    season: f64,
    price: f64,
    holiday: f64,
    event: f64,
    noise: f64,
}

struct Column {
    id: &'static str,
    label: &'static str,
    meaning: &'static str,
    unit: &'static str,
    decimals: u8,
    /// Accepted values of one row of a comparison.
    bounds: (i64, i64),
    combine: Combine,
    commercial: bool,
}

const REGION: [Column; 6] = [
    Column {
        id: "income",
        label: "Income",
        meaning: "Sales of the period without taxes",
        unit: "MXN",
        decimals: 2,
        bounds: (0, 100_000_000),
        combine: Combine::Sum,
        commercial: false,
    },
    Column {
        id: "customers",
        label: "Customers",
        meaning: "Persons who paid or were part of a paid group",
        unit: "persons",
        decimals: 0,
        bounds: (0, 100_000),
        combine: Combine::Sum,
        commercial: false,
    },
    Column {
        id: "spend",
        label: "Spend for each customer",
        meaning: "Income without taxes divided by customers",
        unit: "MXN",
        decimals: 2,
        bounds: (0, 20_000),
        combine: Combine::Mean,
        commercial: true,
    },
    Column {
        id: "price",
        label: "Average price",
        meaning: "Average price of what the organization sells, without taxes",
        unit: "MXN",
        decimals: 2,
        bounds: (1, 20_000),
        combine: Combine::Mean,
        commercial: true,
    },
    HOLIDAYS,
    Column {
        id: "events",
        label: "Days with an event",
        meaning: "Part of the days with a local event that brings visitors",
        unit: "part of the days",
        decimals: 6,
        bounds: (0, 1),
        combine: Combine::Mean,
        commercial: false,
    },
];

const HOLIDAYS: Column = Column {
    id: "holidays",
    label: "Holidays",
    meaning: "Part of the days that are a public holiday",
    unit: "part of the days",
    decimals: 6,
    bounds: (0, 1),
    combine: Combine::Mean,
    commercial: false,
};

const SHOPS: [Column; 6] = [
    Column {
        id: "sales",
        label: "Sales",
        meaning: "Sales of the period without taxes",
        unit: "MXN",
        decimals: 2,
        bounds: (0, 100_000_000),
        combine: Combine::Sum,
        commercial: false,
    },
    Column {
        id: "tickets",
        label: "Tickets",
        meaning: "Paid tickets",
        unit: "tickets",
        decimals: 0,
        bounds: (0, 1_000_000),
        combine: Combine::Sum,
        commercial: false,
    },
    Column {
        id: "ticket",
        label: "Average ticket",
        meaning: "Sales without taxes divided by tickets",
        unit: "MXN",
        decimals: 2,
        bounds: (0, 5_000),
        combine: Combine::Mean,
        commercial: true,
    },
    Column {
        id: "price",
        label: "Price index",
        meaning: "Price of a fixed basket, where 100 is the usual price",
        unit: "index",
        decimals: 2,
        bounds: (10, 1_000),
        combine: Combine::Mean,
        commercial: true,
    },
    HOLIDAYS,
    Column {
        id: "promotion",
        label: "Days with a promotion",
        meaning: "Part of the days with a promotion",
        unit: "part of the days",
        decimals: 6,
        bounds: (0, 1),
        combine: Combine::Mean,
        commercial: false,
    },
];

const OFFICES: [Column; 1] = [Column {
    id: "days",
    label: "Days until the answer",
    meaning: "Calendar days from the request until the answer",
    unit: "days",
    decimals: 0,
    bounds: (0, 730),
    combine: Combine::Mean,
    commercial: false,
}];

impl Scenario {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Region, Self::Shops, Self::Offices];

    /// The short name for commands and reports.
    pub fn name(self) -> &'static str {
        match self {
            Self::Region => "region",
            Self::Shops => "shops",
            Self::Offices => "offices",
        }
    }

    fn columns_with_meaning(self) -> &'static [Column] {
        match self {
            Self::Region => &REGION,
            Self::Shops => &SHOPS,
            Self::Offices => &OFFICES,
        }
    }

    /// The names of the numbers in each line.
    pub fn columns(self) -> impl Iterator<Item = &'static str> {
        self.columns_with_meaning().iter().map(|column| column.id)
    }

    /// The names of the numbers as a person reads them.
    pub(crate) fn labels(self) -> impl Iterator<Item = &'static str> {
        self.columns_with_meaning()
            .iter()
            .map(|column| column.label)
    }

    /// The categories of the comparison: their name, and the name and label of each one.
    pub(crate) fn segment(self) -> Segment {
        let (id, label, levels): (_, _, &[(&str, &str)]) = match self {
            Self::Region => (
                "sector",
                "Sector",
                &[
                    ("hotel", "Hotel"),
                    ("restaurant", "Restaurant"),
                    ("tour", "Tours"),
                ],
            ),
            Self::Shops => (
                "category",
                "Category",
                &[
                    ("food", "Food"),
                    ("clothing", "Clothing"),
                    ("home", "Home"),
                    ("care", "Personal care"),
                ],
            ),
            Self::Offices => (
                "procedure",
                "Procedure",
                &[
                    ("construction", "Construction license"),
                    ("business", "Business permit"),
                    ("property", "Property certificate"),
                ],
            ),
        };
        let level = |&(id, label): &(&str, &str)| Level {
            id: id.to_owned(),
            label: label.to_owned(),
        };
        Segment {
            id: id.to_owned(),
            label: label.to_owned(),
            levels: levels.iter().map(level).collect(),
        }
    }

    fn sizes(self) -> Option<Sizes> {
        match self {
            Self::Region => Some(Sizes {
                season: 0.20,
                price: -0.8,
                holiday: 0.06,
                event: 0.10,
                noise: 0.15,
            }),
            Self::Shops => Some(Sizes {
                season: 0.10,
                price: -1.5,
                holiday: 0.04,
                event: 0.05,
                noise: 0.12,
            }),
            Self::Offices => None,
        }
    }

    /// One number of a comparison.
    pub(crate) fn field(self, id: &str) -> Option<Field> {
        let column = self.columns_with_meaning().iter().find(|it| it.id == id)?;
        let unit = 10_i64.pow(u32::from(column.decimals));
        Some(Field {
            id: column.id.to_owned(),
            label: column.label.to_owned(),
            meaning: column.meaning.to_owned(),
            unit: column.unit.to_owned(),
            decimals: column.decimals,
            min: column.bounds.0 * unit,
            max: column.bounds.1 * unit,
            combine: column.combine,
            commercial: column.commercial,
        })
    }

    /// The comparison of this scenario, for each category and period.
    pub fn benchmark(self, unit: PeriodUnit, periods: i32) -> Study {
        let (title, purpose, row, field) = match self {
            Self::Region => (
                "Spend for each customer by sector",
                "See how the spend of my customers compares with my sector",
                RowUnit::Day,
                "spend",
            ),
            Self::Shops => (
                "Average ticket by category",
                "See how my average ticket compares with other shops",
                RowUnit::Day,
                "ticket",
            ),
            Self::Offices => (
                "Days until the answer by procedure",
                "See how long each procedure takes here and in other municipalities",
                RowUnit::Record,
                "days",
            ),
        };
        let first_period = Period::containing(unit, date(FIRST_YEAR, 1, 1));
        Study {
            format: FORMAT,
            title: title.to_owned(),
            purpose: purpose.to_owned(),
            row,
            first_period,
            last_period: first_period.plus(periods - 1),
            fields: self.field(field).into_iter().collect(),
            segments: vec![self.segment()],
            analysis: Analysis::Benchmark {
                measures: vec![Measure {
                    field: field.to_owned(),
                    statistics: vec![Statistic::Rows, Statistic::Organizations],
                }],
            },
            rules: Rules {
                min_organizations: 5,
                min_rows: 3,
                min_group: 5,
                max_rows: 200_000,
            },
        }
    }

    /// The model of this scenario, with one row for each week. The offices have none.
    pub fn regression(self, training: i32, test: u32, min_organizations: u32) -> Option<Study> {
        let (title, purpose, target, event) = match self {
            Self::Region => (
                "What moves the income of a week",
                "Estimate the effect of the price, holidays and events",
                "income",
                "events",
            ),
            Self::Shops => (
                "What moves the sales of a week",
                "Estimate the effect of the price, holidays and promotions",
                "sales",
                "promotion",
            ),
            Self::Offices => return None,
        };
        let mut fields: Vec<Field> = [target, "price", "holidays", event]
            .iter()
            .filter_map(|id| self.field(id))
            .collect();
        // A logarithm needs a positive number, and a week has more income than a day.
        let income = fields.first_mut()?;
        income.min = 100 * 10_i64.pow(u32::from(income.decimals));
        income.max *= 7;
        let term = |field: &str, transform| Term {
            field: field.to_owned(),
            transform,
        };
        let first_period = Period::containing(PeriodUnit::Month, date(FIRST_YEAR, 1, 1));
        Some(Study {
            format: FORMAT,
            title: title.to_owned(),
            purpose: purpose.to_owned(),
            row: RowUnit::Week,
            first_period,
            last_period: first_period.plus(training + i32::try_from(test).ok()? - 1),
            fields,
            segments: Vec::new(),
            analysis: Analysis::Regression(Regression {
                target: term(target, Transform::Log),
                features: vec![
                    Feature::Season,
                    Feature::Number(term("price", Transform::Log)),
                    Feature::Number(term("holidays", Transform::None)),
                    Feature::Number(term(event, Transform::None)),
                ],
                organization_effects: true,
                penalty: Penalty::Automatic,
                test_periods: test,
            }),
            rules: Rules {
                min_organizations,
                min_rows: 3,
                min_group: min_organizations,
                max_rows: 1_000,
            },
        })
    }
}

/// The part of the year without work in Mexico: the public holidays, and Thursday and Friday of the holy week.
fn is_holiday(day: Date) -> bool {
    let monday = |month, week| {
        day.month() == month && day.weekday() == Weekday::Monday && (day.day() - 1) / 7 + 1 == week
    };
    let fixed = matches!(
        (day.month(), day.day()),
        (1, 1) | (5, 1) | (9, 16) | (12, 25)
    );
    let to_easter = easter(day.year()).since(day).map(|span| span.get_days());
    fixed
        || monday(2, 1)
        || monday(3, 3)
        || monday(11, 3)
        || to_easter.is_ok_and(|days| days == 2 || days == 3)
}

/// Easter Sunday of the Gregorian calendar, with the method of Meeus, Jones and Butcher.
fn easter(year: i16) -> Date {
    let y = i32::from(year);
    let (a, b, c) = (y % 19, y / 100, y % 100);
    let h = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let position = h + l - 7 * m + 114;
    let small = |number: i32| i8::try_from(number).unwrap_or(1);
    date(year, small(position / 31), small(position % 31 + 1))
}

/// The days until the answer: many short ones and a long tail. An office closes a request that passes the limit, so the number is drawn again.
fn request_days(random: &mut Random, median: f64) -> f64 {
    let limit = OFFICES[0].bounds.1 as f64;
    loop {
        let days = (median * (0.6 * random.normal()).exp()).round().max(1.0);
        if days <= limit {
            return days;
        }
    }
}

/// One product line of one branch.
struct Counter {
    branch: usize,
    category: usize,
    /// Its part of the income of the organization.
    share: f64,
    /// The usual spend of one customer or ticket.
    spend: f64,
}

/// The parts of an organization that do not change.
struct Business {
    counters: Vec<Counter>,
    /// The usual income of one week.
    income: f64,
    price: f64,
}

fn region_business(random: &mut Random) -> Business {
    let category = match random.unit() {
        chance if chance < 0.4 => 0,
        chance if chance < 0.8 => 1,
        _ => 2,
    };
    let (customers, spend) = match category {
        0 => (
            random.between(10.0, 120.0) * random.between(0.35, 0.80),
            random.between(800.0, 3_000.0),
        ),
        1 => (random.between(40.0, 300.0), random.between(300.0, 900.0)),
        _ => (random.between(8.0, 60.0), random.between(500.0, 2_500.0)),
    };
    Business {
        counters: vec![Counter {
            branch: 0,
            category,
            share: 1.0,
            spend,
        }],
        income: 7.0 * customers * spend,
        price: spend * random.between(0.6, 0.9),
    }
}

fn shops_business(random: &mut Random) -> Business {
    let mut sold: Vec<usize> = (0..4).filter(|_| random.chance(0.8)).collect();
    if sold.is_empty() {
        sold.push(random.below(4));
    }
    let tickets: Vec<f64> = sold.iter().map(|_| random.between(80.0, 900.0)).collect();
    let mut counters = Vec::new();
    for branch in 0..=random.below(6) {
        for (&category, &spend) in sold.iter().zip(&tickets) {
            counters.push(Counter {
                branch,
                category,
                share: random.between(20.0, 150.0) * spend,
                spend,
            });
        }
    }
    let day: f64 = counters.iter().map(|counter| counter.share).sum();
    for counter in &mut counters {
        counter.share /= day;
    }
    Business {
        counters,
        income: 7.0 * day,
        price: 100.0,
    }
}

impl Effects {
    fn draw(random: &mut Random, sizes: &Sizes, common: Option<(&Self, f64)>) -> Self {
        let mut mix = |size: f64, common: f64, part: f64| {
            (1.0 - part).sqrt() * common + part.sqrt() * size.abs() * random.normal()
        };
        match common {
            // The usual effect of a season has no sign, so it is random for each group.
            None => Self {
                season: [(); 12].map(|()| mix(sizes.season, 0.0, 1.0)),
                price: sizes.price,
                holiday: sizes.holiday,
                event: sizes.event,
            },
            Some((common, part)) => Self {
                season: common.season.map(|effect| mix(sizes.season, effect, part)),
                price: mix(sizes.price, common.price, part),
                holiday: mix(sizes.holiday, common.holiday, part),
                event: mix(sizes.event, common.event, part),
            },
        }
    }
}

/// A value that moves around zero and remembers a part of the week before.
struct Wave {
    memory: f64,
    deviation: f64,
    now: f64,
}

impl Wave {
    fn new(random: &mut Random, memory: f64, deviation: f64) -> Self {
        Self {
            memory,
            deviation,
            now: deviation * random.normal(),
        }
    }

    fn next(&mut self, random: &mut Random) -> f64 {
        let new = (1.0 - self.memory * self.memory).sqrt() * self.deviation * random.normal();
        self.now = self.memory * self.now + new;
        self.now
    }
}

impl Plan {
    fn difficulty(&self, position: usize) -> Difficulty {
        match position {
            _ if self.organizations < GROUP_WITH_DIFFICULTIES => Difficulty::None,
            0 => Difficulty::Large,
            1 => Difficulty::Sparse,
            2 => Difficulty::Gaps,
            _ => Difficulty::None,
        }
    }

    /// Enough months for a plan that includes the month of a day.
    pub fn months_until(day: Date) -> u32 {
        let years = i32::from(day.year()) - i32::from(FIRST_YEAR);
        u32::try_from(years * 12 + i32::from(day.month())).unwrap_or(1)
    }

    /// The first day, and the first day after the last month.
    fn days(&self) -> (Date, Date) {
        let first = date(FIRST_YEAR, 1, 1);
        (first, first.saturating_add(i64::from(self.months).months()))
    }

    /// Generates every organization.
    pub fn generate(&self) -> Vec<Organization> {
        let sizes = self.scenario.sizes();
        let mut random = Random::new(self.seed, 0);
        let common = sizes
            .as_ref()
            .map(|sizes| Effects::draw(&mut random, sizes, None));
        let speeds: Vec<f64> = [(15.0, 45.0), (6.0, 25.0), (3.0, 10.0)]
            .map(|(low, high)| random.between(low, high))
            .to_vec();
        let organizations = (0..self.organizations).map(|position| {
            let mut random = Random::new(self.seed, position as u64 + 1);
            let difficulty = self.difficulty(position);
            match (&sizes, &common) {
                (Some(sizes), Some(common)) => {
                    let effects =
                        Effects::draw(&mut random, sizes, Some((common, self.difference)));
                    let lines = self.weeks(&mut random, difficulty, &effects, sizes.noise);
                    Organization {
                        difficulty,
                        effects: Some(effects),
                        lines,
                    }
                }
                _ => Organization {
                    difficulty,
                    effects: None,
                    lines: self.requests(&mut random, difficulty, &speeds),
                },
            }
        });
        organizations.collect()
    }

    /// Lines of each day. The days of one week add up to the income of the planted formula.
    fn weeks(
        &self,
        random: &mut Random,
        difficulty: Difficulty,
        effects: &Effects,
        noise: f64,
    ) -> Vec<Line> {
        let mut business = match self.scenario {
            Scenario::Shops => shops_business(random),
            Scenario::Region | Scenario::Offices => region_business(random),
        };
        if difficulty == Difficulty::Large {
            business.income *= LARGE;
        }
        let mut noise = Wave::new(random, NOISE_MEMORY, noise);
        let mut price = Wave::new(random, PRICE_MEMORY, PRICE_DEVIATION);
        let (first, end) = self.days();
        let to_monday = first.weekday().until(Weekday::Monday);
        let mut monday = first.saturating_add(i64::from(to_monday).days());
        let mut lines = Vec::new();
        while monday < end {
            let days: [Date; DAYS] =
                std::array::from_fn(|day| monday.saturating_add((day as i64).days()));
            let (noise, price) = (noise.next(random), price.next(random));
            let mut event = [false; DAYS];
            if random.chance(EVENT_CHANCE) {
                let length = 1 + random.below(4);
                let start = random.below(DAYS + 1 - length);
                event[start..start + length].fill(true);
            }
            let holidays = days.map(is_holiday);
            let count = |days: &[bool]| days.iter().filter(|&&day| day).count() as f64;
            let month = Period::containing(PeriodUnit::Month, monday).position();
            let change = effects.season[month]
                + effects.price * price
                + effects.holiday * count(&holidays)
                + effects.event * count(&event)
                + noise;
            let income = business.income * change.exp();
            let mut shares = [0.10, 0.11, 0.12, 0.13, 0.18, 0.20, 0.16];
            for share in &mut shares {
                *share *= (0.1 * random.normal()).exp();
            }
            let all: f64 = shares.iter().sum();
            let skipped = difficulty == Difficulty::Sparse && !random.chance(SPARSE);
            let mut missing = [false; REGION.len()];
            if difficulty == Difficulty::Gaps {
                missing = missing.map(|_| random.chance(GAPS));
            }
            monday = monday.saturating_add((DAYS as i64).days());
            if skipped {
                continue;
            }
            for (day, share) in shares.iter().enumerate() {
                for counter in &business.counters {
                    let sold = income * counter.share * share / all;
                    let spend = counter.spend * price.exp();
                    let buyers = (sold / spend).round().max(1.0);
                    let values = [
                        sold,
                        buyers,
                        sold / buyers,
                        business.price * price.exp(),
                        f64::from(u8::from(holidays[day])),
                        f64::from(u8::from(event[day])),
                    ];
                    let known = values.iter().zip(&missing);
                    lines.push(Line {
                        date: days[day],
                        branch: counter.branch,
                        category: counter.category,
                        values: known
                            .map(|(&value, &missing)| (!missing).then_some(value))
                            .collect(),
                    });
                }
            }
        }
        lines
    }

    /// One line for each request to an office.
    fn requests(&self, random: &mut Random, difficulty: Difficulty, speeds: &[f64]) -> Vec<Line> {
        let (first, end) = self.days();
        let procedures: Vec<(usize, f64, f64)> = speeds
            .iter()
            .enumerate()
            .filter_map(|(category, speed)| {
                let size = random.between(15.0, 200.0);
                let median = (speed * (0.3 * random.normal()).exp()).clamp(3.0, 45.0);
                random.chance(0.95).then_some((category, size, median))
            })
            .collect();
        let size = if difficulty == Difficulty::Large {
            LARGE
        } else {
            1.0
        };
        let mut lines = Vec::new();
        let mut month = first;
        while month < end {
            let next = month.saturating_add(1.month());
            let length = usize::try_from(month.days_in_month()).unwrap_or(28);
            for &(category, usual, median) in &procedures {
                let count = (size * usual * (0.1 * random.normal()).exp()).round() as u32;
                for _ in 0..count {
                    let day = random.below(length) as i64;
                    let days = request_days(random, median);
                    let kept = difficulty != Difficulty::Sparse || random.chance(SPARSE);
                    let missing = difficulty == Difficulty::Gaps && random.chance(GAPS);
                    if kept {
                        lines.push(Line {
                            date: month.saturating_add(day.days()),
                            branch: 0,
                            category,
                            values: vec![(!missing).then_some(days)],
                        });
                    }
                }
            }
            month = next;
        }
        lines
    }
}

/// Why an organization cannot take part in a study of its scenario.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabError {
    /// The study has a field that the scenario does not generate.
    UnknownField(String),
    /// The rows do not fit.
    Table(TableError),
    /// The calculation failed.
    Compute(ComputeError),
}

impl Organization {
    /// The records of this organization for a study of its scenario.
    ///
    /// # Errors
    ///
    /// Fails when the study has a field of another scenario.
    pub fn records(&self, scenario: Scenario, study: &Study) -> Result<Vec<Record>, LabError> {
        let mut columns = Vec::new();
        for field in &study.fields {
            let position = scenario.columns().position(|id| id == field.id);
            let position = position.ok_or_else(|| LabError::UnknownField(field.id.clone()))?;
            columns.push((position, 10_f64.powi(i32::from(field.decimals))));
        }
        let record = |line: &Line| Record {
            date: line.date,
            levels: study.segments.iter().map(|_| line.category).collect(),
            values: columns
                .iter()
                .map(|&(column, unit)| {
                    let value = (line.values[column]? * unit).round() as i64;
                    Some(Amount::from_units(value))
                })
                .collect(),
        };
        Ok(self.lines.iter().map(record).collect())
    }

    /// The checked rows of this organization for a study of its scenario.
    ///
    /// # Errors
    ///
    /// Fails when the study does not fit the scenario.
    pub fn table(&self, scenario: Scenario, study: &Study) -> Result<Table, LabError> {
        let records = self.records(scenario, study)?;
        Table::new(study, rows(study, &records)).map_err(LabError::Table)
    }
}

#[cfg(test)]
mod tests {
    use guild_compute::check_size;

    use super::*;

    fn plan(scenario: Scenario) -> Plan {
        Plan {
            scenario,
            seed: 5,
            organizations: 6,
            months: 12,
            difference: 0.0,
        }
    }

    #[test]
    fn no_request_passes_the_limit() {
        let mut random = Random::new(1, 0);
        let longest = (0..2_000_000)
            .map(|_| request_days(&mut random, 45.0))
            .fold(0.0, f64::max);
        assert!((500.0..=730.0).contains(&longest), "{longest}");
    }

    #[test]
    fn finds_the_holidays() {
        let holidays: Vec<String> = (0..366)
            .map(|day| date(2024, 1, 1).saturating_add(i64::from(day).days()))
            .filter(|&day| is_holiday(day))
            .map(|day| day.to_string())
            .collect();
        let expected = [
            "2024-01-01",
            "2024-02-05",
            "2024-03-18",
            "2024-03-28",
            "2024-03-29",
            "2024-05-01",
            "2024-09-16",
            "2024-11-18",
            "2024-12-25",
        ];
        assert_eq!(holidays, expected);
        assert_eq!(easter(2025), date(2025, 4, 20));
        assert_eq!(easter(2038), date(2038, 4, 25));
    }

    #[test]
    fn a_seed_gives_the_same_organizations() {
        for scenario in Scenario::ALL {
            let plan = plan(scenario);
            assert_eq!(plan.generate(), plan.generate());
            let more = Plan {
                organizations: 7,
                ..plan
            }
            .generate();
            assert_eq!(
                more[..6],
                plan.generate(),
                "a new organization changes no other one"
            );
            let other = Plan { seed: 6, ..plan };
            assert_ne!(plan.generate(), other.generate());
        }
    }

    #[test]
    fn every_study_is_valid_and_accepts_the_data() {
        for scenario in Scenario::ALL {
            let studies = [
                Some(scenario.benchmark(PeriodUnit::Month, 12)),
                Some(scenario.benchmark(PeriodUnit::Quarter, 4)),
                scenario.regression(12, 3, 5),
            ];
            for study in studies.into_iter().flatten() {
                assert_eq!(study.problems(), []);
                assert_eq!(study.timing_problems(date(2026, 1, 1)), []);
                assert_eq!(check_size(&study, guild_study::limits::GROUP), Ok(()));
                for organization in plan(scenario).generate() {
                    let table = organization.table(scenario, &study).unwrap();
                    assert!(!table.rows().is_empty());
                }
            }
        }
    }

    #[test]
    fn the_difficult_organizations_are_difficult() {
        for scenario in Scenario::ALL {
            let study = scenario.benchmark(PeriodUnit::Month, 12);
            let organizations = plan(scenario).generate();
            let missing = |organization: &Organization| {
                let table = organization.table(scenario, &study).unwrap();
                let all = table.rows().len() as f64;
                let missing = table.rows().iter().filter(|row| row.values[0].is_none());
                missing.count() as f64 / all
            };
            assert_eq!(missing(&organizations[1]), 0.0);
            assert!((0.01..0.25).contains(&missing(&organizations[2])));
            let days = |organization: &Organization| {
                let mut days: Vec<Date> = organization.lines.iter().map(|line| line.date).collect();
                days.dedup();
                days.len()
            };
            if scenario != Scenario::Offices {
                assert!(days(&organizations[1]) < 300 && days(&organizations[2]) == 52 * 7);
            }
        }
    }

    /// The rows of a week must follow the formula of `docs/scenarios.md`, or every measured error is wrong.
    #[test]
    fn a_week_adds_up_to_the_planted_formula() {
        for scenario in [Scenario::Region, Scenario::Shops] {
            let plan = Plan {
                organizations: 3,
                months: 48,
                ..plan(scenario)
            };
            let study = scenario.regression(45, 3, 3).unwrap();
            let noise = scenario.sizes().unwrap().noise;
            for organization in plan.generate() {
                let effects = organization.effects.unwrap();
                let table = organization.table(scenario, &study).unwrap();
                let rest: Vec<f64> = table
                    .rows()
                    .iter()
                    .map(|row| {
                        let value = |field: usize| row.values[field].unwrap() as f64;
                        (value(0) / 100.0).ln()
                            - effects.season[row.period.position()]
                            - effects.price * (value(1) / 100.0).ln()
                            - effects.holiday * value(2) * 7e-6
                            - effects.event * value(3) * 7e-6
                    })
                    .collect();
                let count = rest.len() as f64;
                let mean = rest.iter().sum::<f64>() / count;
                let deviation =
                    (rest.iter().map(|rest| (rest - mean).powi(2)).sum::<f64>() / count).sqrt();
                assert!(
                    (deviation / noise - 1.0).abs() < 0.2,
                    "{deviation} is not {noise}"
                );
            }
        }
    }
}
