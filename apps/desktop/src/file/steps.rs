//! The three steps that connect a file, and the questions that are open in each one.

use super::findings::Place;

/// A step of the page that connects a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// Which file it is and how the app reads it.
    File,
    /// Where the file has what the study asks for.
    Columns,
    /// Which rows of the file count.
    Rows,
}

/// How many questions are open in each step, in the order of the steps.
pub type Open = [usize; Step::ALL.len()];

impl Step {
    /// The steps in their order.
    pub const ALL: [Self; 3] = [Self::File, Self::Columns, Self::Rows];

    /// The step that has a part of the page.
    pub fn of(place: &Place) -> Self {
        match place {
            Place::Reading => Self::File,
            Place::Date | Place::Field(_) | Place::Segment(_) => Self::Columns,
            Place::Rows => Self::Rows,
        }
    }

    /// The place of the step in the order, from zero.
    pub fn number(self) -> usize {
        self as usize
    }

    /// The step at a place of the order.
    pub fn at(number: usize) -> Option<Self> {
        Self::ALL.get(number).copied()
    }

    /// The step after this one.
    pub fn next(self) -> Option<Self> {
        Self::at(self.number() + 1)
    }

    /// The step before this one.
    pub fn before(self) -> Option<Self> {
        self.number().checked_sub(1).and_then(Self::at)
    }
}

/// The step at which the page of a file opens: the first one with an open question, or the last one when the file needs no answer. Without a file that the app can read, it is the step of the file.
pub fn opens_at(open: Option<&Open>) -> Step {
    let Some(open) = open else {
        return Step::File;
    };
    let asks = Step::ALL.into_iter().find(|step| open[step.number()] > 0);
    asks.unwrap_or(Step::Rows)
}

/// Where a person is on the way through a file. The page of the file owns it and is the only one that changes it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Way {
    /// The step that the person sees. A file that the page did not place yet has none.
    now: Option<Step>,
    /// The open questions of the file, if the page has one that the app can read.
    open: Option<Open>,
}

impl Way {
    /// The step that the person sees.
    pub fn now(&self) -> Step {
        self.now.unwrap_or(Step::File)
    }

    /// How many questions are open in one step.
    pub fn open_at(&self, step: Step) -> usize {
        self.open.map_or(0, |open| open[step.number()])
    }

    /// How many questions are open in the whole file.
    pub fn open(&self) -> usize {
        self.open.map_or(0, |open| open.iter().sum())
    }

    /// The first step with an open question.
    pub fn asks(&self) -> Option<Step> {
        Step::ALL.into_iter().find(|step| self.open_at(*step) > 0)
    }

    /// Another file comes, so the step of the file before means nothing.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Takes the open questions of the file as it is now. The first time for a file, it chooses the step at which the page opens. After that the person stays where they are.
    pub fn follow(&mut self, open: Open) {
        self.open = Some(open);
        if self.now.is_none() {
            self.now = Some(opens_at(self.open.as_ref()));
        }
    }

    /// The person goes to a step.
    pub fn go(&mut self, step: Step) {
        self.now = Some(step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_opens_at_the_first_step_with_an_open_question() {
        assert_eq!(opens_at(Some(&[0, 2, 1])), Step::Columns);
        assert_eq!(opens_at(Some(&[1, 2, 0])), Step::File);
        assert_eq!(opens_at(Some(&[0, 0, 3])), Step::Rows);
    }

    #[test]
    fn a_file_without_an_open_question_opens_at_the_last_step() {
        assert_eq!(opens_at(Some(&[0, 0, 0])), Step::Rows);
    }

    #[test]
    fn a_page_without_a_file_that_the_app_can_read_opens_at_the_file() {
        assert_eq!(opens_at(None), Step::File);
        assert_eq!(Way::default().now(), Step::File);
    }

    #[test]
    fn an_answer_leaves_the_person_at_their_step() {
        let mut way = Way::default();
        way.follow([0, 2, 1]);
        assert_eq!(way.now(), Step::Columns);
        // The last question of the step has its answer, and the person still sees their choices.
        way.follow([0, 0, 1]);
        assert_eq!((way.now(), way.asks()), (Step::Columns, Some(Step::Rows)));
        assert_eq!((way.open(), way.open_at(Step::Rows)), (1, 1));
    }

    #[test]
    fn another_file_opens_at_its_own_step() {
        let mut way = Way::default();
        way.follow([0, 2, 0]);
        way.go(Step::File);
        way.forget();
        assert_eq!((way.now(), way.open()), (Step::File, 0));
        way.follow([0, 0, 0]);
        assert_eq!(way.now(), Step::Rows);
    }

    #[test]
    fn every_place_of_a_finding_has_one_step() {
        assert_eq!(Step::of(&Place::Reading), Step::File);
        assert_eq!(Step::of(&Place::Date), Step::Columns);
        assert_eq!(Step::of(&Place::Field("a".into())), Step::Columns);
        assert_eq!(Step::of(&Place::Segment("a".into())), Step::Columns);
        assert_eq!(Step::of(&Place::Rows), Step::Rows);
        assert_eq!(Step::File.before(), None);
        assert_eq!(Step::Rows.next(), None);
        assert_eq!(
            Step::File.next(),
            Step::Columns.next().and_then(Step::before)
        );
    }
}
