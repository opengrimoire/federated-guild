use guild_compute::{BenchmarkSelection, Release, Selection, sources_refusal};
use guild_study::{
    Analysis, Combine, FORMAT, Field, Level, Measure, Period, PeriodUnit, RowUnit, Rules, Segment,
    Statistic, Study,
};
use jiff::civil::date;

use super::*;
use crate::decimal::Factor;
use crate::file::Choices;
use crate::mapping::{Dash, DateSource, FieldLink, Filter, Keep, NumberSource};
use crate::suggest::suggest;

fn field(id: &str, label: &str, unit: &str, max: i64) -> Field {
    Field {
        id: id.into(),
        label: label.into(),
        meaning: "Sin impuestos".into(),
        unit: unit.into(),
        decimals: 2,
        min: 0,
        max: max * 100,
        combine: Combine::Sum,
        commercial: false,
    }
}

fn level(id: &str, label: &str) -> Level {
    Level {
        id: id.into(),
        label: label.into(),
    }
}

/// The income of the first three months of 2025 in two zones.
fn study() -> Study {
    Study {
        format: FORMAT,
        title: "Ingresos".into(),
        purpose: "Comparar los ingresos".into(),
        row: RowUnit::Record,
        first_period: Period::containing(PeriodUnit::Month, date(2025, 1, 1)),
        last_period: Period::containing(PeriodUnit::Month, date(2025, 3, 1)),
        fields: vec![field("income", "Ingresos", "MXN", 100_000)],
        segments: vec![Segment {
            id: "zone".into(),
            label: "Zona".into(),
            levels: vec![level("north", "Norte"), level("south", "Sur")],
        }],
        analysis: Analysis::Benchmark {
            measures: vec![Measure {
                field: "income".into(),
                statistics: vec![Statistic::Rows],
            }],
        },
        rules: Rules {
            min_organizations: 5,
            min_rows: 3,
            min_group: 5,
            max_rows: 1_000,
        },
    }
}

fn open(text: &str) -> DataFile {
    DataFile::open(text.as_bytes(), &Choices::default()).expect("a table")
}

/// The findings and the rows with the suggested connection after a change by the person.
fn result(
    text: &str,
    study: &Study,
    change: impl FnOnce(&mut Mapping),
) -> (Vec<Finding>, Report, Result<Prepared, Vec<Finding>>) {
    let file = open(text);
    let mut mapping = suggest(&file, study, None).mapping;
    change(&mut mapping);
    let connection = connect(&file, study, &mapping, None);
    let findings = connection.findings().to_vec();
    let report = connection.report().clone();
    (findings.clone(), report, connection.confirm(&findings))
}

fn incomes(prepared: &Prepared) -> Vec<Option<i64>> {
    prepared.rows.iter().map(|row| row.values[0]).collect()
}

fn set_income(
    mapping: &mut Mapping,
    change: impl FnOnce(&mut Option<Mark>, &mut Factor, &mut Option<Dash>),
) {
    let link = mapping.fields.get_mut("income").expect("a suggestion");
    let NumberSource::Column {
        mark, factor, dash, ..
    } = &mut link.source
    else {
        panic!("the income has a column");
    };
    change(mark, factor, dash);
}

const NORMAL: &str = "Fecha;Zona;Ingresos\n\
    03/01/2025;Norte;1.200,50\n\
    15/02/2025;Sur;800,00\n\
    28/03/2025;Norte;950,25\n";

#[test]
fn a_usual_file_connects_without_a_question() {
    let (findings, report, prepared) = result(NORMAL, &study(), |_| {});
    assert!(findings.is_empty(), "{findings:?}");
    let prepared = prepared.expect("nothing is open");
    assert_eq!(
        incomes(&prepared),
        [Some(120_050), Some(80_000), Some(95_025)]
    );
    assert_eq!(prepared.rows[1].levels, [1]);
    assert_eq!((report.rows, report.used), (3, 3));
    assert_eq!(report.marks["income"], Mark::Comma);
    assert_eq!(report.order, Some(DateOrder::DayFirst));
}

#[test]
fn a_number_with_two_meanings_needs_an_answer() {
    let text = "Fecha,Zona,Ingresos\n2025-01-03,Norte,\"1,200\"\n2025-02-03,Sur,\"2,300\"\n2025-03-28,Sur,\"4,100\"\n";
    let (findings, _, prepared) = result(text, &study(), |_| {});
    assert!(matches!(&findings[..], [Finding::UnclearNumbers { .. }]));
    assert!(prepared.is_err());
    let answer = |answer| {
        let (_, _, prepared) = result(text, &study(), |mapping| {
            set_income(mapping, |mark, _, _| *mark = Some(answer));
        });
        incomes(&prepared.expect("the answer is enough"))[0]
    };
    assert_eq!(answer(Mark::Point), Some(120_000));
    assert_eq!(answer(Mark::Comma), Some(120));
}

#[test]
fn a_date_with_two_meanings_needs_an_answer() {
    let text = "Fecha,Zona,Ingresos\n01/02/2025,Norte,10.5\n02/03/2025,Sur,20.5\n";
    let (findings, _, prepared) = result(text, &study(), |_| {});
    assert!(matches!(&findings[..], [Finding::UnclearDates { .. }]));
    assert!(prepared.is_err());
    let (_, _, prepared) = result(text, &study(), |mapping| {
        let Some(DateSource::Column { order, .. }) = &mut mapping.date else {
            panic!("the date has a column");
        };
        *order = Some(DateOrder::DayFirst);
    });
    let rows = prepared.expect("the answer is enough").rows;
    assert_eq!(
        rows[0].period.position(),
        study().first_period.position() + 1
    );
}

#[test]
fn dates_and_numbers_that_contradict_each_other_stop() {
    let dates = NORMAL.replace("03/01/2025", "01/31/2025");
    let numbers = NORMAL.replace("800,00", "800.55");
    for (text, is_expected) in [
        (
            dates,
            (|finding| matches!(finding, Finding::MixedDates { .. })) as fn(&Finding) -> bool,
        ),
        (numbers, |finding| {
            matches!(finding, Finding::MixedNumbers { .. })
        }),
    ] {
        let (findings, _, prepared) = result(&text, &study(), |_| {});
        assert!(findings.iter().any(is_expected), "{findings:?}");
        assert!(prepared.is_err());
    }
}

#[test]
fn totals_are_left_out_and_shown() {
    let text = format!("{NORMAL}Total;;2.950,75\n");
    let (findings, report, prepared) = result(&text, &study(), |_| {});
    assert!(
        matches!(&findings[..], [Finding::Totals { dated: 0, .. }]),
        "{findings:?}"
    );
    assert_eq!(findings[0].need(), Need::Nothing);
    assert_eq!(report.totals, 1);
    assert_eq!(prepared.expect("a total needs no answer").rows.len(), 3);
}

#[test]
fn equal_rows_need_an_answer() {
    let text = format!("{NORMAL}28/03/2025;Norte;950,25\n");
    let (findings, _, prepared) = result(&text, &study(), |_| {});
    assert!(matches!(&findings[..], [Finding::EqualRows { .. }]));
    assert!(prepared.is_err());
    for (answer, count) in [(Keep::Keep, 4), (Keep::LeaveOut, 3)] {
        let (_, _, prepared) = result(&text, &study(), |mapping| mapping.equal_rows = Some(answer));
        assert_eq!(prepared.expect("the answer is enough").rows.len(), count);
    }
}

#[test]
fn a_value_outside_the_limits_is_never_clipped() {
    let text = NORMAL.replace("800,00", "100.000,01");
    let (findings, _, prepared) = result(&text, &study(), |_| {});
    let [
        Finding::OutOfBounds {
            count: 1,
            of: 3,
            largest,
            ..
        },
    ] = &findings[..]
    else {
        panic!("{findings:?}");
    };
    assert_eq!(largest, "100000.01");
    assert_eq!(incomes(&prepared.expect("confirmed"))[1], None);
    let file = open(&text);
    let mapping = suggest(&file, &study(), None).mapping;
    let open = connect(&file, &study(), &mapping, None).confirm(&[]);
    assert_eq!(open, Err(findings));
}

#[test]
fn a_number_that_does_not_fit_is_outside_the_limits() {
    let text = NORMAL.replace("800,00", "99999999999999999999999,00");
    let (findings, _, _) = result(&text, &study(), |_| {});
    let is_outside = |finding: &Finding| matches!(finding, Finding::OutOfBounds { .. });
    assert!(findings.iter().any(is_outside), "{findings:?}");
}

#[test]
fn another_unit_is_a_question() {
    let factor = |text: &str| {
        let (findings, _, _) = result(text, &study(), |_| {});
        findings.into_iter().find_map(|finding| match finding {
            Finding::Factor { factor, .. } => Some(factor),
            _ => None,
        })
    };
    let thousands = NORMAL.replace("Ingresos", "Ingresos (miles de pesos)");
    assert_eq!(factor(&thousands).as_deref(), Some("1000"));
    let cents = "Fecha,Zona,Ingresos\n2025-01-03,Norte,12005000\n2025-02-03,Sur,80000000\n2025-03-28,Sur,95025000\n";
    assert_eq!(factor(cents).as_deref(), Some("0.001"));
    let dollars = NORMAL.replace("Ingresos", "Ingresos USD");
    let (findings, _, _) = result(&dollars, &study(), |_| {});
    assert!(matches!(&findings[..], [Finding::OtherUnit { unit, .. }] if unit == "USD"));
    let (findings, _, prepared) = result(&thousands, &study(), |mapping| {
        set_income(mapping, |_, factor, _| {
            *factor = "1000".parse().expect("a factor")
        });
    });
    assert!(
        findings
            .iter()
            .all(|finding| !matches!(finding, Finding::Factor { .. }))
    );
    // 1,200.50 thousands are more than the limit of 100,000.
    assert_eq!(prepared.expect_err("all values are outside").len(), 1);
}

#[test]
fn a_dash_and_a_word_are_never_zero_without_an_answer() {
    let text = NORMAL.replace("800,00", "-");
    let (findings, _, prepared) = result(&text, &study(), |_| {});
    assert!(
        matches!(&findings[..], [Finding::Dashes { .. }]),
        "{findings:?}"
    );
    assert!(prepared.is_err());
    for (answer, value) in [(Dash::Zero, Some(0)), (Dash::Missing, None)] {
        let (_, _, prepared) = result(&text, &study(), |mapping| {
            set_income(mapping, |_, _, dash| *dash = Some(answer));
        });
        assert_eq!(incomes(&prepared.expect("the answer is enough"))[1], value);
    }
    let text = NORMAL.replace("800,00", "cerrado");
    let (findings, _, prepared) = result(&text, &study(), |_| {});
    assert!(matches!(&findings[..], [Finding::NotNumbers { .. }]));
    assert!(
        prepared.is_err(),
        "one of three rows is too much to confirm"
    );
}

#[test]
fn a_new_category_is_a_question() {
    let text = format!("{NORMAL}29/03/2025;Centro;100,00\n");
    let (findings, _, prepared) = result(&text, &study(), |_| {});
    let [
        Finding::UnknownTexts {
            texts, count: 1, ..
        },
    ] = &findings[..]
    else {
        panic!("{findings:?}");
    };
    assert_eq!(texts, &[("Centro".to_owned(), 1)]);
    assert!(prepared.is_err());
    let (_, report, prepared) = result(&text, &study(), |mapping| {
        let Some(SegmentLink::Column { texts, .. }) = mapping.segments.get_mut("zone") else {
            panic!("the zone has a column");
        };
        texts.insert("Centro".into(), None);
    });
    assert_eq!(report.other_categories, 1);
    assert_eq!(prepared.expect("the answer is enough").rows.len(), 3);
}

#[test]
fn a_filter_must_know_every_text() {
    let text = "Fecha,Zona,Estado,Ingresos\n2025-01-03,Norte,Pagado,10.5\n2025-02-03,Sur,Cancelado,20.5\n2025-03-28,Sur,Pagado,30.5\n";
    let filter = |texts: &[(&str, Keep)]| Filter {
        column: ColumnRef {
            name: Some("Estado".into()),
            number: 1,
        },
        texts: texts
            .iter()
            .map(|&(text, keep)| (text.to_owned(), keep))
            .collect(),
    };
    let one = filter(&[("Pagado", Keep::Keep)]);
    let (findings, _, _) = result(text, &study(), |mapping| mapping.filters.push(one));
    assert!(matches!(
        &findings[0],
        Finding::UnknownFilterTexts { count: 1, .. }
    ));
    let (findings, _, _) = result(text, &study(), |_| {});
    assert!(matches!(&findings[..], [Finding::Cancelled { .. }]));
    let both = filter(&[("Pagado", Keep::Keep), ("Cancelado", Keep::LeaveOut)]);
    let (_, report, prepared) = result(text, &study(), |mapping| mapping.filters.push(both));
    assert_eq!((report.filtered, report.used), (1, 2));
    let prepared = prepared.expect("only an empty month");
    let (_, _, all) = result(text, &study(), |_| {});
    assert_ne!(prepared.sources, all.expect("no question").sources);
}

/// The history of the member finds a second reading of the same file only when the sources show it.
#[test]
fn the_sources_show_every_answer_about_the_file() {
    let study = study();
    let sources = |text: &str, change: fn(&mut Mapping)| {
        let (findings, _, prepared) = result(text, &study, change);
        prepared
            .unwrap_or_else(|_| panic!("something is open: {findings:?}"))
            .sources
    };
    let income = |sources: &Sources| sources.fields["income"].answers.clone();
    let pair = |doubt: &str, answer: &str| (doubt.to_owned(), answer.to_owned());

    let unclear = "Fecha,Zona,Ingresos\n2025-01-03,Norte,\"1,200\"\n2025-02-03,Sur,\"2,300\"\n2025-03-28,Sur,\"4,100\"\n";
    let point = sources(unclear, |mapping| {
        set_income(mapping, |mark, _, _| *mark = Some(Mark::Point));
    });
    let comma = sources(unclear, |mapping| {
        set_income(mapping, |mark, _, _| *mark = Some(Mark::Comma));
    });
    assert_eq!(income(&point), [pair("comma", "thousands")].into());
    assert_eq!(income(&comma), [pair("comma", "decimals")].into());

    let dash = NORMAL.replace("800,00", "-");
    let dash = sources(&dash, |mapping| {
        set_income(mapping, |_, _, dash| *dash = Some(Dash::Zero));
    });
    assert_eq!(income(&dash)["dash"], "zero");

    let equal = format!("{NORMAL}28/03/2025;Norte;950,25\nTotal;;100,00\n");
    let kept = sources(&equal, |mapping| mapping.equal_rows = Some(Keep::Keep));
    let answers = [
        pair("date order", "day first"),
        pair("equal rows", "keep"),
        pair("totals", "leave out"),
    ];
    assert_eq!(kept.answers, answers.into());

    // A file without the doubts says nothing about them, also with an old answer.
    let clean =
        "Fecha,Zona,Ingresos\n2025-01-03,Norte,1200\n2025-02-03,Sur,2300\n2025-03-28,Sur,4100\n";
    let clean = sources(clean, |mapping| {
        mapping.equal_rows = Some(Keep::LeaveOut);
        set_income(mapping, |_, _, dash| *dash = Some(Dash::Zero));
    });
    assert!(income(&clean).is_empty() && clean.answers.is_empty());
}

#[test]
fn other_months_are_left_out_and_empty_months_are_shown() {
    let text = NORMAL.replace("15/02/2025", "15/02/2024");
    let (findings, report, _) = result(&text, &study(), |_| {});
    assert_eq!((report.other_periods, report.used), (1, 2));
    assert!(findings.iter().any(|finding| {
        matches!(finding, Finding::EmptyPeriods { periods } if periods == &[study().first_period.plus(1)])
    }));
    let old = NORMAL.replace("2025", "2023");
    let (findings, _, prepared) = result(&old, &study(), |_| {});
    assert!(matches!(findings[0], Finding::NoRows { .. }));
    assert!(prepared.is_err());
}

#[test]
fn a_file_that_ends_inside_a_month_says_so() {
    let mut text = "Fecha,Zona,Ingresos\n".to_owned();
    for (month, days) in [(1, 31), (2, 28), (3, 12)] {
        for day in 1..=days {
            text += &format!("2025-{month:02}-{day:02},Norte,{day}.5\n");
        }
    }
    let (findings, _, _) = result(&text, &study(), |_| {});
    let last = study().last_period;
    assert!(
        matches!(&findings[..], [Finding::PartialPeriod { period, .. }] if *period == last),
        "{findings:?}"
    );
}

#[test]
fn a_changed_study_asks_again() {
    let file = open(NORMAL);
    let mut study = study();
    let mapping = suggest(&file, &study, None).mapping;
    study.fields[0].meaning = "Con impuestos".into();
    let findings = connect(&file, &study, &mapping, None).findings().to_vec();
    assert!(matches!(&findings[..], [Finding::ChangedField { .. }]));
}

#[test]
fn next_month_needs_only_the_differences() {
    let study = study();
    let (_, _, prepared) = result(NORMAL, &study, |_| {});
    let saved = prepared.expect("no question").saved;
    let stored = Saved::from_json(&saved.to_json().expect("text")).expect("the same");
    assert_eq!(stored, saved);
    let mapping = &saved.mapping;

    let same = open(&NORMAL.replace("800,00", "805,00"));
    assert_eq!(suggest(&same, &study, Some(&stored)).mapping, *mapping);
    let connection = connect(&same, &study, mapping, Some(&stored.shape));
    assert!(connection.findings().is_empty());

    // The name of the income changed, so only the income is open.
    let changed = open(&NORMAL.replace("Ingresos", "Folio"));
    let next = suggest(&changed, &study, Some(&stored)).mapping;
    assert_eq!(
        (&next.date, &next.segments),
        (&mapping.date, &mapping.segments)
    );
    let findings = connect(&changed, &study, &next, None).findings().to_vec();
    assert!(matches!(&findings[..], [Finding::NoSource { target }] if target == "income"));
}

#[test]
fn a_category_that_a_new_study_does_not_have_is_an_open_question() {
    let (_, _, prepared) = result(NORMAL, &study(), |_| {});
    let saved = prepared.expect("no question").saved;
    let mut fewer = study();
    let removed = fewer.segments[0].levels.remove(0);
    let segment = fewer.segments[0].id.clone();
    let file = open(NORMAL);
    let next = suggest(&file, &fewer, Some(&saved)).mapping;
    let Some(SegmentLink::Column { texts, .. }) = next.segments.get(&segment) else {
        panic!("the column stays: {next:?}");
    };
    assert!(texts.values().flatten().all(|level| *level != removed.id));
    let findings = connect(&file, &fewer, &next, None).findings().to_vec();
    let [Finding::UnknownTexts { texts: unknown, .. }, ..] = &findings[..] else {
        panic!("{findings:?}");
    };
    // Each text is in one place only, because the interface shows both lists together.
    assert!(!unknown.is_empty());
    assert!(unknown.iter().all(|(text, _)| !texts.contains_key(text)));

    let mut other = study();
    other.segments[0].id = "another".to_owned();
    let next = suggest(&file, &other, Some(&saved)).mapping;
    assert!(!next.segments.contains_key(&segment));
}

#[test]
fn another_export_of_the_same_table_can_follow() {
    let other = NORMAL.replace(';', "\t").replace("1.200,50", "1200,50");
    let sources = |text: &str| {
        let (_, _, prepared) = result(text, &study(), |_| {});
        prepared.expect("no question").sources
    };
    let earlier = Release {
        study: study(),
        sources: sources(NORMAL),
        contributors: ["one".to_owned()].into(),
        lost: 0,
        assumed_lost: 0,
        counts: Vec::new(),
        selection: Selection::Benchmark(BenchmarkSelection {
            visible: Vec::new(),
            hidden: Vec::new(),
        }),
    };
    assert_eq!(
        sources_refusal([earlier.origin()], &study(), &sources(&other)),
        Ok(())
    );
}

#[test]
fn two_columns_for_one_field_stay_open() {
    let text = "Fecha,Zona,Ventas,Ingreso\n2025-01-03,Norte,10.5,11.5\n2025-02-03,Sur,20.5,21.5\n";
    let file = open(text);
    let suggestion = suggest(&file, &study(), None);
    assert!(!suggestion.mapping.fields.contains_key("income"));
    assert_eq!(suggestion.columns["income"].len(), 2);
}

#[test]
fn a_decimal_comma_that_divides_the_columns_stops() {
    let text = "Fecha,Zona,Ingresos\n2025-01-03,Norte,1200,50\n2025-02-03,Sur,800,25\n2025-03-28,Sur,950,75\n";
    let (findings, _, prepared) = result(text, &study(), |_| {});
    let is_wider = |finding: &Finding| matches!(finding, Finding::WiderRows { .. });
    assert!(findings.iter().any(is_wider), "{findings:?}");
    assert!(prepared.is_err());
}

#[test]
fn months_as_columns_stop() {
    let text = "Zona,Enero,Febrero,Marzo\nNorte,10.5,11.5,12.5\nSur,20.5,21.5,22.5\n";
    let (findings, _, prepared) = result(text, &study(), |_| {});
    assert!(findings.contains(&Finding::MonthColumns));
    assert!(prepared.is_err());
}

/// A line for every second day of the study, from the place and the day.
fn table(names: &str, line: impl Fn(usize, Date) -> String) -> String {
    let days = (1..=3).flat_map(|month| (1..=28).step_by(2).map(move |day| (month, day)));
    let lines = days
        .enumerate()
        .map(|(place, (month, day))| line(place, date(2025, month, day)));
    std::iter::once(names.to_owned())
        .chain(lines)
        .map(|line| line + "\n")
        .collect()
}

/// Sales in one zone with different incomes.
fn incomes_table(name: &str, income: impl Fn(usize) -> String) -> String {
    table(&format!("Fecha,Zona,{name}"), |place, day| {
        format!("{day},Norte,{}", income(place))
    })
}

fn kinds(findings: &[Finding]) -> Vec<String> {
    let kind = |finding| serde_json::to_value(finding).expect("a finding")["kind"].clone();
    let kinds = findings.iter().map(kind);
    kinds
        .map(|kind| kind.as_str().expect("a name").to_owned())
        .collect()
}

/// Saves the connection of a file after an answer and suggests it for the next one.
fn next(
    text: &str,
    change: impl FnOnce(&mut Mapping),
    next: &str,
) -> (Vec<Finding>, Result<Prepared, Vec<Finding>>) {
    let (_, _, prepared) = result(text, &study(), change);
    let saved = prepared.expect("the first file connects").saved;
    let file = open(next);
    let mapping = suggest(&file, &study(), Some(&saved)).mapping;
    let connection = connect(&file, &study(), &mapping, Some(&saved.shape));
    let findings = connection.findings().to_vec();
    (findings.clone(), connection.confirm(&findings))
}

#[test]
fn a_saved_mark_does_not_decide_about_the_other_mark() {
    let points = incomes_table("Ingresos", |place| format!("1.2{place:02}"));
    let commas = points.replace(",1.2", ";1,2").replace(",N", ";N");
    let commas = commas.replacen("Fecha,Zona,", "Fecha;Zona;", 1);
    let thousands =
        |mapping: &mut Mapping| set_income(mapping, |mark, _, _| *mark = Some(Mark::Comma));
    let (findings, prepared) = next(&points, thousands, &points.replace("1.2", "1.3"));
    assert!(findings.is_empty(), "{findings:?}");
    assert_eq!(
        incomes(&prepared.expect("the same doubt"))[0],
        Some(130_000)
    );
    let (findings, prepared) = next(&points, thousands, &commas);
    assert_eq!(kinds(&findings), ["unclear_numbers"]);
    assert!(prepared.is_err());
}

#[test]
fn a_saved_connection_does_not_follow_a_number_to_another_column() {
    let first = table("Fecha,Zona,Ventas,Ventas", |place, day| {
        format!("{day},Norte,{place}.50,777.50")
    });
    let more = table("Fecha,Zona,Ventas,Ventas,Ventas", |place, day| {
        format!("{day},Norte,5.50,{place}.50,777.50")
    });
    let choose = |mapping: &mut Mapping| {
        let source = NumberSource::column(ColumnRef {
            name: Some("Ventas".into()),
            number: 1,
        });
        let link = FieldLink::new(&study().fields[0], source);
        mapping.fields.insert("income".into(), link);
    };
    let (findings, _) = next(&first, choose, &first);
    assert!(findings.is_empty(), "{findings:?}");
    let (findings, prepared) = next(&first, choose, &more);
    assert_eq!(kinds(&findings), ["no_source"]);
    assert!(prepared.is_err());
}

#[test]
fn answers_about_the_rows_of_a_file_are_not_kept() {
    let once = NORMAL.to_owned() + "28/03/2025;Norte;950,25\n";
    let keep = |mapping: &mut Mapping| mapping.equal_rows = Some(Keep::Keep);
    let (findings, _) = next(&once, keep, &once);
    assert_eq!(kinds(&findings), ["equal_rows"]);
}

#[test]
fn a_change_of_the_usual_size_is_a_question() {
    let pesos = incomes_table("Ingresos", |place| format!("{}.5", 20_000 + place));
    let small = incomes_table("Ingresos", |place| format!("{}.5", 20 + place));
    let (findings, _) = next(&pesos, |_| {}, &pesos.replace(",20", ",31"));
    assert!(findings.is_empty(), "{findings:?}");
    for (first, second, larger) in [(&pesos, &small, false), (&small, &pesos, true)] {
        let (findings, _) = next(first, |_| {}, second);
        let [Finding::ChangedSize { is_larger, .. }] = &findings[..] else {
            panic!("{findings:?}");
        };
        assert_eq!(*is_larger, larger);
        assert_eq!(findings[0].need(), Need::Confirm);
    }
}

#[test]
fn a_saved_connection_holds_no_value_of_the_file() {
    let (_, _, prepared) = result(NORMAL, &study(), |_| {});
    let text = prepared.expect("no question").saved.to_json();
    let text = text.expect("text");
    for value in ["1200", "1.200", "800", "950", "120050", "95025"] {
        assert!(!text.contains(value), "{value} in {text}");
    }
}

#[test]
fn a_comma_inside_a_number_that_moves_the_cells_is_a_question() {
    let text = table("Fecha,Zona,Ingresos,Notas", |place, day| {
        format!("{day},Norte,1,2{place:02},")
    });
    let (findings, _, _) = result(&text, &study(), |_| {});
    assert_eq!(kinds(&findings), ["extra_cells"]);
    assert_eq!(findings[0].need(), Need::Confirm);
}

#[test]
fn units_in_a_name_need_a_confirmation() {
    let named = |name| {
        let text = incomes_table(name, |place| format!("{}.5", 10 + place));
        kinds(&result(&text, &study(), |_| {}).0)
    };
    assert!(named("Ingresos").is_empty());
    assert!(named("Ingresos MXN").is_empty());
    assert_eq!(named("Ingresos US$"), ["other_unit"]);
    assert_eq!(named("Ingresos MDD"), ["other_unit", "factor"]);
    assert_eq!(named("Ingresos (miles)"), ["factor"]);
}

#[test]
fn another_currency_stays_a_question_with_a_factor() {
    let text = incomes_table("Ingresos USD", |place| format!("{}.5", 10 + place));
    let (findings, _, _) = result(&text, &study(), |mapping| {
        set_income(mapping, |_, factor, _| {
            *factor = "17.2".parse().expect("a factor");
        });
    });
    assert_eq!(kinds(&findings), ["other_unit"]);
}

#[test]
fn a_year_with_two_digits_is_never_a_day_without_an_answer() {
    let text = incomes_table("Ingresos", |place| format!("{place}.5")).replace("\n2025-", "\n25-");
    let (findings, _, prepared) = result(&text, &study(), |_| {});
    assert_eq!(kinds(&findings), ["unclear_dates"]);
    assert!(prepared.is_err());
    let (findings, report, _) = result(&text, &study(), |mapping| {
        let Some(DateSource::Column { order, .. }) = &mut mapping.date else {
            panic!("the date has a column");
        };
        *order = Some(DateOrder::YearFirst);
    });
    assert!(findings.is_empty(), "{findings:?}");
    assert_eq!((report.rows, report.used), (42, 42));
}

#[test]
fn months_between_days_can_be_subtotals() {
    let text = incomes_table("Ingresos", |place| format!("{place}.5")) + "Enero 2025,Norte,98\n";
    let (findings, _, prepared) = result(&text, &study(), |_| {});
    assert_eq!(kinds(&findings), ["maybe_totals"]);
    assert!(prepared.is_err());
}

#[test]
fn a_long_pause_is_a_question_in_any_place() {
    let all = incomes_table("Ingresos", |place| format!("{place}.5"));
    let without = |start: &str, end: &str| -> String {
        let is_out = |line: &&str| (start..=end).contains(&line.get(..10).unwrap_or_default());
        let lines = all.lines().filter(|line| !is_out(line));
        lines.map(|line| format!("{line}\n")).collect()
    };
    let findings = |text: &str| kinds(&result(text, &study(), |_| {}).0);
    assert!(findings(&all).is_empty());
    assert!(findings(&without("2025-02-04", "2025-02-08")).is_empty());
    assert_eq!(
        findings(&without("2025-02-04", "2025-02-27")),
        ["partial_period"]
    );
    // One late sale of another year does not hide the end of the file.
    let late = without("2025-03-10", "2025-03-31") + "2025-12-30,Norte,1.5\n";
    assert_eq!(findings(&late), ["partial_period", "other_periods"]);
}

#[test]
fn a_column_that_says_yes_to_cancelled_is_a_question() {
    let text = table("Fecha,Zona,Ingresos,Cancelada", |place, day| {
        let answer = if place % 9 == 0 { "Sí" } else { "No" };
        format!("{day},Norte,{place}.5,{answer}")
    });
    let (findings, _, _) = result(&text, &study(), |_| {});
    assert_eq!(kinds(&findings), ["cancelled"]);
}

#[test]
fn a_narrow_cell_of_excel_is_not_an_empty_cell() {
    let text = NORMAL.replace("800,00", "####");
    let (findings, _, _) = result(&text, &study(), |_| {});
    assert_eq!(kinds(&findings), ["not_numbers"]);
}

#[test]
fn attack_a_name_as_long_as_a_file_is_no_name_of_a_column() {
    let long = "n".repeat(crate::error::limits::NAME + 1);
    let text = format!("Fecha;{long};Ingresos\n03/01/2025;Norte;1.200,50\n15/02/2025;Sur;800,00\n");
    let file = open(&text);
    let names: Vec<Option<&str>> = file
        .columns
        .iter()
        .map(|column| column.name.as_deref())
        .collect();
    assert_eq!(names, [Some("Fecha"), None, Some("Ingresos")]);
    assert_eq!(file.columns[1].number, 2);
}

#[test]
fn attack_a_text_as_long_as_a_file_is_no_category() {
    let long = "x".repeat(crate::mapping::TEXT_BYTES + 1);
    let text = format!("{NORMAL}29/03/2025;{long};100,00\n");
    let (findings, _, prepared) = result(&text, &study(), |_| {});
    assert!(
        matches!(&findings[..], [Finding::TooManyTexts { .. }]),
        "{:?}",
        kinds(&findings)
    );
    assert!(prepared.is_err());
}
