use jiff::civil::date;

use super::*;

fn field(id: &str) -> Field {
    Field {
        id: id.to_owned(),
        label: "Income".to_owned(),
        meaning: "Income of the day, without taxes".to_owned(),
        unit: "MXN".to_owned(),
        decimals: 2,
        min: 1,
        max: 100_000_000,
        combine: Combine::Sum,
        commercial: false,
    }
}

fn level(id: &str) -> Level {
    Level {
        id: id.to_owned(),
        label: id.to_owned(),
    }
}

fn benchmark() -> Study {
    Study {
        format: FORMAT,
        title: "Income by sector".to_owned(),
        purpose: "Compare the income of the season".to_owned(),
        row: RowUnit::Day,
        first_period: "2024-01".parse().unwrap(),
        last_period: "2024-12".parse().unwrap(),
        fields: vec![field("income")],
        segments: vec![Segment {
            id: "sector".to_owned(),
            label: "Sector".to_owned(),
            levels: vec![level("hotel"), level("restaurant"), level("tour")],
        }],
        analysis: Analysis::Benchmark {
            measures: vec![Measure {
                field: "income".to_owned(),
                statistics: vec![Statistic::Rows, Statistic::Organizations],
            }],
        },
        rules: Rules {
            min_organizations: 5,
            min_rows: 3,
            min_group: 7,
            max_rows: 100_000,
        },
    }
}

fn regression() -> Study {
    let term = |id: &str| Term {
        field: id.to_owned(),
        transform: Transform::Log,
    };
    Study {
        fields: vec![field("income"), field("price")],
        segments: Vec::new(),
        analysis: Analysis::Regression(Regression {
            target: term("income"),
            features: vec![Feature::Number(term("price"))],
            organization_effects: true,
            penalty: Penalty::Automatic,
            test_periods: 3,
        }),
        ..benchmark()
    }
}

/// Changes a valid study and returns the problems that appear.
fn problems_after(mut study: Study, change: impl FnOnce(&mut Study)) -> Vec<Problem> {
    assert_eq!(study.problems(), []);
    change(&mut study);
    study.problems()
}

fn model(study: &mut Study) -> &mut Regression {
    match &mut study.analysis {
        Analysis::Regression(model) => model,
        Analysis::Benchmark { .. } => panic!("the study is a benchmark"),
    }
}

#[test]
fn reads_its_own_canonical_bytes() {
    for study in [benchmark(), regression()] {
        let read = Study::from_canonical_bytes(&study.canonical_bytes()).unwrap();
        assert_eq!(read, study);
        assert_eq!(read.hash(), study.hash());
    }
}

/// Another program can compare its own bytes and hash with these. A change here is a change of the format.
#[test]
fn keeps_the_hash_of_a_known_study() {
    let text = String::from_utf8(benchmark().canonical_bytes()).unwrap();
    assert!(
        text.starts_with(r#"{"format":1,"title":"Income by sector","purpose":"#),
        "{text}"
    );
    assert!(
        text.contains(r#""row":"day","first_period":"2024-01","last_period":"2024-12""#),
        "{text}"
    );
    assert_eq!(
        benchmark().hash().to_string(),
        "ecca25ae45460560367ca3da92ee41c63783db436bb01c37a5ba4d6988eef4e5"
    );
}

#[test]
fn every_change_gives_another_hash() {
    let original = benchmark().hash();
    let mut changed = benchmark();
    changed.rules.min_organizations = 6;
    assert_ne!(changed.hash(), original);
    let mut changed = benchmark();
    changed.fields[0].meaning.push('.');
    assert_ne!(changed.hash(), original);
}

#[test]
fn rejects_the_same_content_in_another_form() {
    let bytes = benchmark().canonical_bytes();
    let spaced = String::from_utf8(bytes.clone())
        .unwrap()
        .replacen(':', ": ", 1);
    assert!(matches!(
        Study::from_canonical_bytes(spaced.as_bytes()),
        Err(ReadError::NotCanonical)
    ));
}

#[test]
fn rejects_unknown_versions_fields_and_missing_bounds() {
    let text = String::from_utf8(benchmark().canonical_bytes()).unwrap();
    let read = |text: String| Study::from_canonical_bytes(text.as_bytes());
    assert!(matches!(
        read(text.replacen("\"format\":1", "\"format\":2", 1)),
        Err(ReadError::UnknownFormat(2))
    ));
    assert!(matches!(
        read(text.replacen("\"format\":1", "\"format\":1,\"code\":\"x\"", 1)),
        Err(ReadError::Syntax(_))
    ));
    assert!(matches!(
        read(text.replacen("\"min\":1,", "", 1)),
        Err(ReadError::Syntax(_))
    ));
    assert!(matches!(
        read(text.replacen("\"min\":1,", "\"min\":1.5,", 1)),
        Err(ReadError::Syntax(_))
    ));
    assert!(matches!(
        read(" ".repeat(limits::BYTES + 1)),
        Err(ReadError::TooLarge(_))
    ));
}

#[test]
fn reports_an_invalid_study_when_it_reads_it() {
    let mut study = benchmark();
    study.rules.min_organizations = 1;
    assert!(matches!(
        Study::from_canonical_bytes(&study.canonical_bytes()),
        Err(ReadError::Invalid(_))
    ));
}

#[test]
fn never_accepts_weak_disclosure_rules() {
    let minimum = |value| move |study: &mut Study| study.rules.min_organizations = value;
    assert!(matches!(
        problems_after(regression(), minimum(2))[..],
        [Problem::Rule {
            rule: "min_organizations",
            ..
        }]
    ));
    assert_eq!(problems_after(regression(), minimum(3)), []);
    // The spread between organizations needs more of them.
    assert!(matches!(
        problems_after(benchmark(), minimum(4))[..],
        [Problem::Rule { min: 5, .. }]
    ));
    let group = problems_after(benchmark(), |study| study.rules.min_group = 4);
    assert!(matches!(
        group[..],
        [Problem::Rule {
            rule: "min_group",
            min: 5,
            ..
        }]
    ));
    // When a row is a record, one row can be one customer.
    let rows = problems_after(benchmark(), |study| {
        study.row = RowUnit::Record;
        study.rules.min_rows = 1;
    });
    assert!(matches!(
        rows[..],
        [Problem::Rule {
            rule: "min_rows",
            min: 3,
            ..
        }]
    ));
}

#[test]
fn rejects_bounds_that_contradict_each_other() {
    let reversed = problems_after(regression(), |study| {
        study.fields[0].min = study.fields[0].max
    });
    assert_eq!(reversed, [Problem::Bounds("income".to_owned())]);
    let large = problems_after(regression(), |study| study.fields[0].max = i64::MAX);
    assert_eq!(large, [Problem::Bounds("income".to_owned())]);
}

#[test]
fn rejects_references_that_do_not_exist_or_are_not_used() {
    let unknown = problems_after(regression(), |study| {
        model(study).target.field = "cost".to_owned()
    });
    assert_eq!(
        unknown,
        [
            Problem::Unknown("cost".to_owned()),
            Problem::Unused("income".to_owned())
        ]
    );
    let unused = problems_after(benchmark(), |study| study.fields.push(field("price")));
    assert_eq!(unused, [Problem::Unused("price".to_owned())]);
}

#[test]
fn rejects_repeated_identifiers_and_hidden_characters() {
    let repeated = problems_after(benchmark(), |study| {
        study.segments[0].levels[1].id = "hotel".to_owned()
    });
    assert_eq!(repeated, [Problem::Duplicate("hotel".to_owned())]);
    let hidden = [
        "Income\u{202e}",
        "In\u{ad}come",
        "\u{3164}",
        "\u{2800}",
        "Income\u{fe0f}",
        "Income\u{e0041}",
        "Income\u{301}\u{301}\u{301}",
    ];
    for title in hidden {
        let problems = problems_after(benchmark(), |study| study.title = title.to_owned());
        assert_eq!(problems, [Problem::Text("title".to_owned())], "{title:?}");
    }
    // Some systems write an accent as a character of its own.
    for title in ["Ocupaci\u{f3}n", "Ocupacio\u{301}n", "東京"] {
        let problems = problems_after(benchmark(), |study| study.title = title.to_owned());
        assert_eq!(problems, [], "{title:?}");
    }
    let identifier = problems_after(benchmark(), |study| {
        study.segments[0].id = "The sector".to_owned()
    });
    assert_eq!(identifier, [Problem::Identifier("The sector".to_owned())]);
}

#[test]
fn rejects_models_that_cannot_be_estimated() {
    let logarithm = problems_after(regression(), |study| study.fields[1].min = 0);
    assert_eq!(logarithm, [Problem::Logarithm("price".to_owned())]);
    let itself = problems_after(regression(), |study| {
        let target = model(study).target.clone();
        model(study).features.push(Feature::Number(target));
    });
    assert_eq!(itself, [Problem::TargetAsFeature("income".to_owned())]);
    let season = problems_after(regression(), |study| {
        model(study).features.push(Feature::Season)
    });
    assert!(
        matches!(season[..], [Problem::Model(_)]),
        "nine months of training have no complete year"
    );
    let test = problems_after(regression(), |study| model(study).test_periods = 12);
    assert!(matches!(test[..], [Problem::Model(_)]));
    let records = problems_after(regression(), |study| study.row = RowUnit::Record);
    assert!(matches!(records[..], [Problem::Model(_)]));
}

#[test]
fn accepts_only_periods_that_ended() {
    let study = benchmark();
    assert_eq!(
        study.timing_problems(date(2024, 12, 31)),
        [Problem::Future(study.last_period)]
    );
    assert_eq!(study.timing_problems(date(2025, 1, 1)), []);
}

#[test]
fn commercial_numbers_need_a_delay() {
    let mut study = benchmark();
    study.fields[0].commercial = true;
    assert_eq!(
        study.timing_problems(date(2025, 3, 31)),
        [Problem::TooRecent("income".to_owned())]
    );
    assert_eq!(study.timing_problems(date(2025, 4, 1)), []);
}

#[test]
fn numbers_each_cell_once() {
    let mut study = benchmark();
    study.segments.push(Segment {
        id: "size".to_owned(),
        label: "Size".to_owned(),
        levels: vec![level("small"), level("large")],
    });
    assert_eq!(study.cell_count(), 72);
    for index in 0..study.cell_count() {
        let (period, levels) = study.cell_at(index).unwrap();
        assert_eq!(study.cell_index(period, &levels), Some(index));
    }
    assert_eq!(study.cell_at(72), None);
    assert_eq!(study.cell_index("2025-01".parse().unwrap(), &[0, 0]), None);
    assert_eq!(study.cell_index("2024-Q1".parse().unwrap(), &[0, 0]), None);
    assert_eq!(study.cell_index("2024-01".parse().unwrap(), &[0, 2]), None);
}

/// A week can begin on 31 December, belong to December and end on 6 January.
#[test]
fn a_study_with_weeks_waits_for_its_last_week() {
    let mut study = benchmark();
    study.row = RowUnit::Week;
    assert_eq!(
        study.timing_problems(date(2025, 1, 6)),
        [Problem::Future(study.last_period)]
    );
    assert_eq!(study.timing_problems(date(2025, 1, 7)), []);
}
