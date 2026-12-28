//! Where the numbers of a chart go: an axis on round numbers, the texts below it, and the gaps.

use guild_app::Most;

use crate::app::keys::Step;

/// A chart has about this many spaces between its lines.
const SPACES: f64 = 4.0;
/// How often the axis looks for a better distance. Each time the range grows only a little, so the distance stays the same soon.
const TRIES: usize = 3;
/// More lines than round numbers ever need. It stops an axis where the numbers are too large to count the lines one by one.
const MOST_LINES: usize = 12;

/// The distance between two lines: 1, 2 or 5 with some zeros.
#[derive(Clone, Copy, Debug)]
struct Distance {
    digit: f64,
    power: i32,
}

impl Distance {
    /// A round distance that splits a range in about the usual number of spaces.
    fn of(range: f64) -> Self {
        let rough = range / SPACES;
        #[expect(clippy::cast_possible_truncation, reason = "a power of ten is small")]
        let power = rough.log10().floor() as i32;
        let rest = rough / 10_f64.powi(power);
        // Each limit is in the middle between two digits, by their proportion.
        let (digit, power) = if rest >= 50_f64.sqrt() {
            (1.0, power + 1)
        } else if rest >= 10_f64.sqrt() {
            (5.0, power)
        } else if rest >= 2_f64.sqrt() {
            (2.0, power)
        } else {
            (1.0, power)
        };
        Self { digit, power }
    }

    /// The number at so many distances from zero. A division by a whole power of ten gives the nearest number, so 0.3 is exactly what a person writes as 0.3.
    fn times(self, count: f64) -> f64 {
        let whole = count * self.digit;
        if self.power < 0 {
            whole / 10_f64.powi(-self.power)
        } else {
            whole * 10_f64.powi(self.power)
        }
    }
}

/// The vertical axis.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    low: f64,
    high: f64,
    /// The numbers with a line, from the lowest one.
    pub ticks: Vec<f64>,
    /// Decimals that the ticks need.
    pub decimals: usize,
}

impl Axis {
    /// Finds an axis on round numbers. It starts at zero when the numbers are far from each other, because the zero then costs little space.
    pub fn new(range: Most) -> Self {
        let (mut low, mut high) = (range.low, range.high);
        if low > 0.0 && low < high / 2.0 {
            low = 0.0;
        }
        if high < 0.0 && high > low / 2.0 {
            high = 0.0;
        }
        if low >= high {
            (low, high) = (low.min(0.0), high.max(0.0));
        }
        if !(high - low).is_normal() {
            (low, high) = (0.0, 1.0);
        }
        // The lines around the range, counted from zero.
        let around = |distance: Distance| {
            let size = distance.times(1.0);
            ((low / size).floor(), (high / size).ceil())
        };
        let mut distance = Distance::of(high - low);
        // The round ends make the range larger, and then another distance can fit better.
        for _ in 0..TRIES {
            let (first, last) = around(distance);
            distance = Distance::of(distance.times(last - first));
        }
        let (first, last) = around(distance);
        let lines = std::iter::successors(Some(first), |line| Some(line + 1.0));
        let lines = lines.take_while(|line| *line <= last).take(MOST_LINES);
        Self {
            low: distance.times(first),
            high: distance.times(last),
            ticks: lines.map(|line| distance.times(line)).collect(),
            decimals: usize::try_from(-distance.power).unwrap_or(0),
        }
    }

    /// How high a number is, from 0 at the lowest line to 1 at the highest one.
    #[expect(clippy::cast_possible_truncation, reason = "a place on the screen")]
    pub fn height(&self, value: f64) -> f32 {
        ((value - self.low) / (self.high - self.low)) as f32
    }
}

/// Where a period is, from 0 at the first one to 1 at the last one. One period alone stands in the middle.
#[expect(clippy::cast_precision_loss, reason = "a chart has few periods")]
pub fn across(index: usize, count: usize) -> f32 {
    if count < 2 {
        0.5
    } else {
        index as f32 / (count - 1) as f32
    }
}

/// The period that is nearest to a place, which is 0 at the first one and 1 at the last one.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a chart has few periods, and the place is never negative"
)]
pub fn nearest(place: f32, count: usize) -> usize {
    (place.clamp(0.0, 1.0) * count.saturating_sub(1) as f32).round() as usize
}

/// Which of some places with the same distance keep their text, from the last one back.
pub fn texts_that_fit(count: usize, distance: f32, width: f32) -> impl Iterator<Item = usize> {
    let mut every = 1;
    #[expect(clippy::cast_precision_loss, reason = "a chart has few periods")]
    while every < count && distance * (every as f32) < width {
        every += 1;
    }
    (0..count).rev().step_by(every)
}

/// Splits periods in runs without a gap. The app never joins the two sides of a gap.
pub fn runs<T: Copy>(numbers: impl IntoIterator<Item = Option<T>>) -> Vec<Vec<(usize, T)>> {
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for (index, number) in numbers.into_iter().enumerate() {
        match number {
            Some(number) => run.push((index, number)),
            None if run.is_empty() => {}
            None => runs.push(std::mem::take(&mut run)),
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

/// The period where a key moves, or nothing when the key does not move. It stops at both ends, because time does not go around.
pub fn after(step: Step, from: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match step {
        Step::Left | Step::Down => Some(from.saturating_sub(1)),
        Step::Right | Step::Up => Some((from + 1).min(last)),
        Step::Top => Some(0),
        Step::Bottom => Some(last),
        Step::PageUp | Step::PageDown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(low: f64, high: f64) -> Axis {
        Axis::new(Most { low, high })
    }

    #[test]
    fn the_axis_starts_at_zero_only_when_the_zero_costs_little_space() {
        assert_eq!(axis(120.0, 760.0).low.to_string(), "0");
        assert!(axis(610.0, 760.0).low > 500.0);
        assert_eq!(axis(-760.0, -120.0).high.to_string(), "0");
        assert!(axis(-760.0, -610.0).high < -500.0);
    }

    #[test]
    fn the_axis_has_round_numbers_around_every_number() {
        for (low, high) in [
            (-3.4, 12.9),
            (0.012, 0.019),
            (1_204_000.0, 1_310_500.0),
            (166.0, 340.0),
            (0.0, 1e-9),
            (-9e30, 4e30),
        ] {
            let axis = axis(low, high);
            assert!(axis.low <= low && axis.high >= high, "{axis:?}");
            assert!((3..=7).contains(&axis.ticks.len()), "{axis:?}");
            assert_eq!(axis.ticks.first(), Some(&axis.low));
            assert_eq!(axis.ticks.last(), Some(&axis.high));
            for tick in &axis.ticks {
                let shown: f64 = format!("{tick:.*}", axis.decimals).parse().unwrap();
                assert_eq!(shown.to_string(), tick.to_string(), "{axis:?}");
            }
        }
        assert_eq!(
            axis(166.0, 340.0).ticks,
            [0.0, 100.0, 200.0, 300.0, 400.0],
            "the zero costs little space here"
        );
    }

    #[test]
    fn the_axis_exists_for_every_range() {
        let same = [0.0, 5.0, -5.0, f64::MIN_POSITIVE / 4.0];
        let ranges = same.map(|same| (same, same)).into_iter();
        let strange = [
            (f64::NAN, f64::NAN),
            (f64::MIN, f64::MAX),
            (f64::NEG_INFINITY, f64::INFINITY),
            (9.0, 1.0),
            (1e300, 1e300 + 1e285),
        ];
        for (low, high) in ranges.chain(strange) {
            let axis = axis(low, high);
            assert!(axis.high > axis.low, "{low} to {high} is {axis:?}");
            assert!(axis.ticks.len() <= MOST_LINES);
        }
    }

    #[test]
    fn the_texts_below_the_axis_keep_the_newest_period() {
        let fit = |count, distance, width| {
            let mut kept: Vec<_> = texts_that_fit(count, distance, width).collect();
            kept.sort_unstable();
            kept
        };
        assert_eq!(fit(12, 20.0, 55.0), [2, 5, 8, 11]);
        assert_eq!(fit(3, 100.0, 55.0), [0, 1, 2]);
        assert_eq!(fit(1, 0.0, 55.0), [0]);
        assert_eq!(fit(4, 0.0, 55.0), [3]);
    }

    #[test]
    fn a_gap_splits_a_line_and_a_period_alone_stays_alone() {
        let numbers = [Some('a'), None, Some('c'), Some('d'), None];
        let expected = vec![vec![(0, 'a')], vec![(2, 'c'), (3, 'd')]];
        assert_eq!(runs(numbers), expected);
        assert_eq!(runs([None, Some('b')]), [vec![(1, 'b')]]);
        assert_eq!(runs::<char>([]), Vec::<Vec<_>>::new());
    }

    #[test]
    fn the_keys_stay_inside_of_the_chart() {
        assert_eq!(after(Step::Left, 0, 12), Some(0));
        assert_eq!(after(Step::Right, 11, 12), Some(11));
        assert_eq!(after(Step::Up, 3, 12), Some(4));
        assert_eq!(after(Step::Top, 5, 12), Some(0));
        assert_eq!(after(Step::Bottom, 5, 12), Some(11));
        assert_eq!(after(Step::PageDown, 5, 12), None);
        assert_eq!(after(Step::Right, 0, 0), None);
    }

    #[test]
    fn the_pointer_shows_the_nearest_period() {
        assert_eq!(nearest(-4.0, 12), 0);
        assert_eq!(nearest(0.04, 12), 0);
        assert_eq!(nearest(0.05, 12), 1);
        assert_eq!(nearest(9.0, 12), 11);
        assert_eq!(nearest(0.7, 1), 0);
        assert!((across(0, 1) - 0.5).abs() < f32::EPSILON);
        for index in 0..12 {
            assert_eq!(nearest(across(index, 12), 12), index);
        }
    }
}
