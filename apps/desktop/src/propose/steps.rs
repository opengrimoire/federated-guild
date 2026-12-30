//! The four steps of a new study, and the ones that the person tried to leave.

/// A step of the way to a new study.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// What the study begins with.
    Template,
    /// What the study asks, with its numbers.
    Question,
    /// The parts of the answer: the categories and the periods.
    Parts,
    /// When the study starts and how long it waits, with a summary before the person proposes it.
    Rules,
}

impl Step {
    /// The steps in their order.
    pub const ALL: [Self; 4] = [Self::Template, Self::Question, Self::Parts, Self::Rules];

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

/// Where a person is on the way to a new study. The page of the form owns it and is the only one that changes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    now: Step,
    /// The steps that the person tried to leave. An empty field is a problem only there.
    tried: [bool; Step::ALL.len()],
}

impl Way {
    /// The start of the form, after the person chose a template.
    pub fn new() -> Self {
        Self {
            now: Step::Question,
            tried: [false; Step::ALL.len()],
        }
    }

    /// The step that the person sees.
    pub fn now(&self) -> Step {
        self.now
    }

    /// The person goes to a step.
    pub fn go(&mut self, step: Step) {
        self.now = step;
    }

    /// The person tries to reach a step, so all steps before it have to be complete.
    pub fn try_before(&mut self, step: Step) {
        self.tried[..step.number()].fill(true);
    }

    /// The person tries to propose the study, so all steps have to be complete.
    pub fn try_all(&mut self) {
        self.tried.fill(true);
    }

    /// Whether the person tried to leave a step.
    pub fn has_tried(&self, step: Step) -> bool {
        self.tried[step.number()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_begins_after_the_template() {
        let way = Way::new();
        assert_eq!(way.now(), Step::Question);
        assert!(Step::ALL.iter().all(|step| !way.has_tried(*step)));
    }

    #[test]
    fn a_step_counts_as_tried_when_the_person_wants_to_go_past_it() {
        let mut way = Way::new();
        way.try_before(Step::Parts);
        assert!(way.has_tried(Step::Question));
        assert!(!way.has_tried(Step::Parts) && !way.has_tried(Step::Rules));
        way.try_all();
        assert!(way.has_tried(Step::Parts) && way.has_tried(Step::Rules));
        // Going back changes nothing about what the person tried.
        way.go(Step::Question);
        assert!(way.has_tried(Step::Rules));
    }

    #[test]
    fn the_steps_have_one_order() {
        assert_eq!(Step::Question.before(), Some(Step::Template));
        assert_eq!(Step::Template.before(), None);
        assert_eq!(Step::Parts.next(), Some(Step::Rules));
        assert_eq!(Step::Rules.next(), None);
        for step in Step::ALL {
            assert_eq!(Step::at(step.number()), Some(step));
        }
    }
}
