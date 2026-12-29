//! What left this computer in the example.

use guild_app::examples::OpenFile;
use guild_app::{Fault, NumbersPage, ProposalId, Situation, StudyLine};
use guild_member::SentSum;
use guild_protocol::{Attempt, Sum};
use guild_study::Study;

use super::file::restaurant;

/// One number for each of 4 categories, 2 fields and 12 months.
const COUNTS: usize = 96;
/// The parts of the first sum that enough organizations have, with the numbers of each one.
const VALUES: usize = 432;
/// The name of the invented file, which nobody sees.
const RECORD: &str = "ventas.csv";
/// Seconds between the two sums.
const BETWEEN: i64 = 95;

/// The two sums of a study that got numbers. A study that still calculates sent only the first one.
pub fn sums(line: &StudyLine) -> Vec<SentSum> {
    let Some(last) = line.sent else {
        return Vec::new();
    };
    let sum = |sum, moment, count| SentSum {
        sum,
        attempt: Attempt::First,
        moment,
        count,
    };
    if line.situation == Situation::Running {
        return vec![sum(Sum::Counts, last, COUNTS)];
    }
    vec![
        sum(Sum::Counts, last - BETWEEN, COUNTS),
        sum(Sum::Values, last, VALUES),
    ]
}

/// The numbers of an invented restaurant, as far as these sums took them out of the computer.
pub fn numbers(
    id: &ProposalId,
    study: Study,
    sums: &[SentSum],
    page: usize,
) -> Result<NumbersPage, Fault> {
    if sums.is_empty() {
        return Err(Fault::Unknown);
    }
    let revision = 1;
    let file = OpenFile::open(*id, study, RECORD, restaurant(), revision)?;
    let mut numbers = file.planned_numbers(id, revision, page)?;
    if !sums.iter().any(|sum| sum.sum == Sum::Values) {
        let parts = numbers.parts.iter_mut();
        for line in parts.flat_map(|part| &mut part.lines) {
            line.values = None;
        }
    }
    Ok(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::Example;

    #[test]
    fn the_invented_file_has_no_open_question() {
        let id = Example::numbered(1);
        let file = OpenFile::open(id, Example::asked(), RECORD, restaurant(), 1).unwrap();
        let view = file.view();
        assert!(view.is_ready, "{:?}", view.findings);
    }
}
