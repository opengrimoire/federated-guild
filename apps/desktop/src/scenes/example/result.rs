//! The result of the study that ended, with the gaps that a real one has.

use guild_app::{
    GroupNumbers, Most, OwnNumbers, Part, Range, ResultLine, ResultPage, ResultPart, Spread,
};
use guild_study::{Field, Study};

/// Sales go up in summer and in December.
const SEASON: [f64; 12] = [
    0.92, 0.9, 0.97, 1.04, 0.98, 0.95, 1.06, 1.05, 0.93, 0.99, 1.1, 1.28,
];
/// How the own numbers move around their usual distance from the group.
const OWN_WAY: [f64; 12] = [
    1.0, 1.03, 0.96, 1.02, 0.99, 1.05, 0.97, 1.01, 1.0, 0.95, 1.04, 0.98,
];
/// How far most organizations are from the average, as a part of it.
const SPREAD: f64 = 0.23;
const DAYS_IN_MONTH: u64 = 30;
/// The month without own numbers, counted from zero.
const CLOSED: usize = 8;
/// The first months of clothes have too few participants.
const TOO_FEW: usize = 2;

/// The numbers of one kind of shop: the average of the group for each field, its organizations, and the usual share of the person when they have this kind.
struct Kind {
    averages: [f64; 2],
    organizations: u32,
    own: Option<[f64; 2]>,
}

const KINDS: [Kind; 3] = [
    Kind {
        averages: [212.4, 48.0],
        organizations: 9,
        own: Some([0.85, 1.12]),
    },
    Kind {
        averages: [338.0, 26.5],
        organizations: 7,
        own: None,
    },
    Kind {
        averages: [487.5, 17.2],
        organizations: 5,
        own: None,
    },
];

fn line(study: &Study, month: usize, field: usize, kind: &Kind, is_hidden: bool) -> ResultLine {
    let mean = kind.averages[field] * SEASON[month];
    let deviation = mean * SPREAD;
    let own = kind.own.filter(|_| month != CLOSED);
    let rows = u64::from(kind.organizations) * DAYS_IN_MONTH;
    ResultLine {
        period: study
            .first_period
            .plus(i32::try_from(month).unwrap_or_default()),
        group: (!is_hidden).then_some(GroupNumbers {
            organizations: kind.organizations,
            rows,
            all_rows: Some(Spread {
                mean: mean * 1.02,
                deviation: Some(deviation * 1.4),
            }),
            by_organization: Some(Spread {
                mean,
                deviation: Some(deviation),
            }),
            most: Some(Most {
                low: mean - deviation,
                high: mean + deviation,
            }),
        }),
        own: own.map(|share| OwnNumbers {
            rows: DAYS_IN_MONTH,
            average: mean * share[field] * OWN_WAY[month],
        }),
    }
}

/// The lowest and the highest number of the parts of a field, with or without own numbers.
fn range(parts: &[ResultPart], field: &Field, has_own: bool) -> Option<Range> {
    let is_same = |part: &&ResultPart| {
        part.part.field == field.id && part.lines.iter().any(|line| line.own.is_some()) == has_own
    };
    let lines = parts.iter().filter(is_same).flat_map(|part| &part.lines);
    let numbers = lines.flat_map(|line| {
        let most = line.group.and_then(|group| group.most);
        let own = line.own.map(|own| own.average);
        [most.map(|most| most.low), most.map(|most| most.high), own]
    });
    let numbers: Vec<f64> = numbers.flatten().collect();
    Some(Range {
        field: field.id.clone(),
        has_own,
        low: numbers.iter().copied().reduce(f64::min)?,
        high: numbers.iter().copied().reduce(f64::max)?,
    })
}

/// The one page of a result that shows these parts.
pub fn page(study: &Study, parts: Vec<ResultPart>, hidden: Vec<Part>) -> ResultPage {
    let fields = study.fields.iter();
    let ranges = fields.flat_map(|field| [true, false].map(|own| range(&parts, field, own)));
    ResultPage {
        ranges: ranges.flatten().collect(),
        total: parts.len(),
        parts,
        hidden,
    }
}

/// The result of the study of the example: one kind of shop has own numbers, and the last one has too few participants everywhere.
pub fn result(study: &Study) -> ResultPage {
    let levels = study.segments.iter().flat_map(|segment| &segment.levels);
    let levels: Vec<_> = levels.map(|level| level.label.clone()).collect();
    let part = |field: &Field, level: usize| Part {
        categories: levels.get(level).cloned().into_iter().collect(),
        field: field.id.clone(),
    };
    let mut parts = Vec::new();
    let fields = || study.fields.iter().take(2).enumerate();
    for (kind, numbers) in KINDS.iter().enumerate() {
        for (field, asked) in fields() {
            let is_hidden = |month| kind == 2 && field == 0 && month < TOO_FEW;
            let months = 0..SEASON.len();
            let lines = months.map(|month| line(study, month, field, numbers, is_hidden(month)));
            parts.push(ResultPart {
                part: part(asked, kind),
                lines: lines.collect(),
            });
        }
    }
    // The core sorts by the field after the own parts.
    parts.sort_by_key(|part| {
        let has_own = part.lines.iter().any(|line| line.own.is_some());
        (!has_own, part.part.field != study.fields[0].id)
    });
    let hidden = fields().map(|(_, field)| part(field, KINDS.len()));
    page(study, parts, hidden.collect())
}
