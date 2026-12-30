//! The controls of the form of a study.

use gpui::{App, AppContext, Context, Entity, FocusHandle, Focusable, Subscription, Window};
use guild_app::StudyDraft;
use guild_study::{Combine, RowUnit};

use super::errors::Errors;
use super::form::{Measure, Segment, Time, Written};
use super::page::ProposePage;
use super::steps::Step;
use crate::parts::field::{Field, FieldEvent, Lines};
use crate::texts::propose::Start;

/// Rows of a text that can be long, and of a list of options.
const LONG: u16 = 2;
const OPTIONS: u16 = 3;
/// Rows of a text before it scrolls inside.
const MOST_ROWS: u16 = 8;

/// A place for a text. Each change asks the core again.
pub struct Text {
    pub field: Entity<Field>,
    _change: Subscription,
}

impl Text {
    fn of(field: Entity<Field>, text: &str, cx: &mut Context<ProposePage>) -> Self {
        field.update(cx, |field, cx| field.set_text(text, cx));
        let change = cx.subscribe(&field, |page, _, event, cx| {
            if matches!(event, FieldEvent::Changed) {
                page.changed(cx);
            }
        });
        Self {
            field,
            _change: change,
        }
    }

    /// A text of one line.
    fn short(text: &str, window: &mut Window, cx: &mut Context<ProposePage>) -> Self {
        let field = cx.new(|cx| Field::new(Lines::One, None, window, cx));
        Self::of(field, text, cx)
    }

    /// A text that goes on in the next lines, with this many rows at least.
    fn long(rows: u16, text: &str, window: &mut Window, cx: &mut Context<ProposePage>) -> Self {
        let field =
            cx.new(|cx| Field::new(Lines::Several, None, window, cx).rows(rows..=MOST_ROWS));
        Self::of(field, text, cx)
    }

    pub fn written(&self, cx: &App) -> String {
        self.field.read(cx).text().to_owned()
    }

    fn focus(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

/// The controls of a number to compare.
pub struct MeasureFields {
    pub label: Text,
    pub meaning: Text,
    pub unit: Text,
    pub decimals: u8,
    pub min: Text,
    pub max: Text,
    pub combine: Combine,
    pub commercial: bool,
}

impl MeasureFields {
    fn empty(window: &mut Window, cx: &mut Context<ProposePage>) -> Self {
        Self {
            label: Text::short("", window, cx),
            meaning: Text::long(LONG, "", window, cx),
            unit: Text::short("", window, cx),
            decimals: 0,
            min: Text::short("", window, cx),
            max: Text::short("", window, cx),
            combine: Combine::Mean,
            commercial: true,
        }
    }

    fn written(&self, cx: &App) -> Measure {
        Measure {
            label: self.label.written(cx),
            meaning: one_line(&self.meaning.written(cx)),
            unit: self.unit.written(cx),
            decimals: self.decimals,
            min: self.min.written(cx),
            max: self.max.written(cx),
            combine: self.combine,
            commercial: self.commercial,
        }
    }
}

/// The controls of a list of categories.
pub struct SegmentFields {
    pub label: Text,
    pub lines: Text,
}

impl SegmentFields {
    fn new(label: &str, window: &mut Window, cx: &mut Context<ProposePage>) -> Self {
        Self {
            label: Text::short(label, window, cx),
            lines: Text::long(OPTIONS, "", window, cx),
        }
    }
}

/// A study while the administrator writes it.
pub struct Fields {
    pub title: Text,
    pub purpose: Text,
    pub row: RowUnit,
    pub time: Time,
    pub measures: Vec<MeasureFields>,
    pub segments: Vec<SegmentFields>,
    pub min_group: Text,
    pub decision_days: Text,
    pub exchange_hours: Text,
    /// The focus of the last period, which says the problems of both.
    pub last: FocusHandle,
    /// The focus of the problems of the whole study, which belong to no control.
    pub study: FocusHandle,
    /// The focus of the buttons that add something. They get it after the person removes something.
    pub add_measure: FocusHandle,
    pub add_segment: FocusHandle,
}

impl Fields {
    /// Fills the controls with the numbers of the core and the texts of the template.
    pub fn new(
        draft: &StudyDraft,
        start: Option<&Start>,
        window: &mut Window,
        cx: &mut Context<ProposePage>,
    ) -> Self {
        let text = |of: fn(&Start) -> &'static str| start.map_or("", of);
        let measures = draft.measures.iter().map(|measure| MeasureFields {
            label: Text::short(text(|start| start.label), window, cx),
            meaning: Text::long(LONG, text(|start| start.meaning), window, cx),
            unit: Text::short(text(|start| start.unit), window, cx),
            decimals: measure.decimals,
            min: Text::short(&measure.min.to_string(), window, cx),
            max: Text::short(&measure.max.to_string(), window, cx),
            combine: measure.combine,
            commercial: measure.commercial,
        });
        let measures = measures.collect();
        let segments = start.map(|start| SegmentFields::new(start.category, window, cx));
        let mut count = |number: u32| Text::short(&number.to_string(), window, cx);
        let min_group = count(draft.min_group);
        let decision_days = count(draft.decision_days);
        let exchange_hours = count(draft.exchange_hours);
        let stop = || cx.focus_handle().tab_stop(true);
        let (last, add_measure, add_segment) = (stop(), stop(), stop());
        Self {
            title: Text::long(1, text(|start| start.title), window, cx),
            purpose: Text::long(LONG, text(|start| start.purpose), window, cx),
            row: draft.row,
            time: Time::new(draft.first_period, draft.last_period),
            measures,
            segments: segments.into_iter().collect(),
            min_group,
            decision_days,
            exchange_hours,
            last,
            study: cx.focus_handle(),
            add_measure,
            add_segment,
        }
    }

    /// Adds an empty number and gives it the focus.
    pub fn add_measure(&mut self, window: &mut Window, cx: &mut Context<ProposePage>) {
        let measure = MeasureFields::empty(window, cx);
        window.focus(&measure.label.focus(cx), cx);
        self.measures.push(measure);
    }

    /// Adds an empty list of categories and gives it the focus.
    pub fn add_segment(&mut self, window: &mut Window, cx: &mut Context<ProposePage>) {
        let segment = SegmentFields::new("", window, cx);
        window.focus(&segment.label.focus(cx), cx);
        self.segments.push(segment);
    }

    /// What the person wrote.
    pub fn written(&self, cx: &App) -> Written {
        let segments = self.segments.iter().map(|segment| Segment {
            label: segment.label.written(cx),
            lines: segment.lines.written(cx),
        });
        Written {
            title: one_line(&self.title.written(cx)),
            purpose: one_line(&self.purpose.written(cx)),
            row: self.row,
            time: self.time,
            measures: (self.measures.iter())
                .map(|measure| measure.written(cx))
                .collect(),
            segments: segments.collect(),
            min_group: self.min_group.written(cx),
            decision_days: self.decision_days.written(cx),
            exchange_hours: self.exchange_hours.written(cx),
        }
    }

    /// The first place of a step with a problem, in the order of the page.
    pub fn first_wrong(&self, step: Step, errors: &Errors, cx: &App) -> Option<FocusHandle> {
        let whole = errors.study.first().cloned();
        let mut places = Vec::new();
        match step {
            Step::Template => {}
            Step::Question => {
                places.extend([
                    (&errors.title, self.title.focus(cx)),
                    (&errors.purpose, self.purpose.focus(cx)),
                ]);
                for (measure, errors) in self.measures.iter().zip(&errors.measures) {
                    places.extend([
                        (&errors.label, measure.label.focus(cx)),
                        (&errors.meaning, measure.meaning.focus(cx)),
                        (&errors.unit, measure.unit.focus(cx)),
                        (&errors.min, measure.min.focus(cx)),
                        (&errors.max, measure.max.focus(cx)),
                    ]);
                }
            }
            Step::Parts => {
                for (segment, errors) in self.segments.iter().zip(&errors.segments) {
                    places.extend([
                        (&errors.label, segment.label.focus(cx)),
                        (&errors.levels, segment.lines.focus(cx)),
                    ]);
                }
                places.extend([
                    (&errors.periods, self.last.clone()),
                    (&whole, self.study.clone()),
                ]);
            }
            Step::Rules => places.extend([
                (&errors.group, self.min_group.focus(cx)),
                (&errors.decision, self.decision_days.focus(cx)),
                (&errors.exchange, self.exchange_hours.focus(cx)),
            ]),
        }
        let mut places = places.into_iter();
        let (_, focus) = places.find(|(error, _)| error.is_some())?;
        Some(focus)
    }
}

/// A study has no line breaks in its texts, so the lines of a person become one.
fn one_line(text: &str) -> String {
    let lines = text.lines().map(str::trim);
    let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    lines.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_of_a_text_become_one() {
        assert_eq!(
            one_line("With taxes.\n\n Without tips.\n"),
            "With taxes. Without tips."
        );
        assert_eq!(one_line("\n"), "");
    }
}
