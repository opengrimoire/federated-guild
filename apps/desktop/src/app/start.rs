//! What the page shows while the data is not open, and the problems that the app meets while it works.

use gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement, SharedString, Styled, div, prelude::*,
};
use guild_app::{Fault, GroupView, Overview};

use crate::assets::Icon;
use crate::format::{list, moment};
use crate::parts::button::{Button, Status};
use crate::parts::icon::icon;
use crate::parts::late::{Late, in_the_middle};
use crate::parts::news::{news, silent_news};
use crate::parts::problem::problem;
use crate::parts::style::TextStyles;
use crate::texts::{common, faults, language};
use crate::theme::{theme, u};
use crate::work::{Desk, Loaded};

/// Largest width of a problem in the middle of the page.
const PROBLEM: f32 = 480.0;

/// The page while there is no data: nothing, a wait, or why the data did not open.
pub fn without_data(desk: &Entity<Desk>, cx: &App) -> AnyElement {
    let language = language(cx);
    let state = desk.read(cx);
    let slow = state.is_slow().then(|| {
        news("slow", Some(common::slow_keyring(language).into()))
            .max_w(u(PROBLEM))
            .text_color(theme(cx).text_2)
            .into_any_element()
    });
    match state.overview() {
        Loaded::Fault(fault) => {
            let text = SharedString::from(faults::fault(language, fault));
            let desk = desk.clone();
            let again = Button::new("try-again", common::try_again(language))
                .status(
                    state
                        .is_opening()
                        .then(|| Status::Busy(common::loading(language).into())),
                )
                .on_press(move |_, _, cx| desk.update(cx, Desk::try_again));
            let problem = silent_news("fault", text.clone())
                .max_w(u(PROBLEM))
                .child(problem(text, cx));
            in_the_middle(
                [problem.into_any_element(), again.into_any_element()]
                    .into_iter()
                    .chain(slow),
            )
            .into_any_element()
        }
        Loaded::Waiting | Loaded::Ready(_) => match slow {
            Some(slow) => in_the_middle([slow]).into_any_element(),
            None => Late::new("opening", common::opening(language)).into_any_element(),
        },
    }
}

/// The problems that go on while the app works. Each one has a line at the top of the page.
pub fn troubles(overview: &Overview, cx: &App) -> Vec<AnyElement> {
    let language = language(cx);
    let own = overview.fault.as_ref();
    let own = own.map(|fault| (faults::fault(language, fault), None));
    let groups = by_fault(&overview.groups);
    let groups = groups.into_iter().map(|(fault, groups)| {
        let names: Vec<&str> = groups.iter().map(|group| group.name.as_str()).collect();
        let problem = faults::trouble(language, fault);
        let text = common::problem_of(language, list(language, &names), problem);
        // The time of one group says nothing about the others.
        let answered = match groups.as_slice() {
            [group] => group.answered,
            _ => None,
        };
        let answered =
            answered.map(|answered| common::last_answer(language, moment(language, answered)));
        (text, answered)
    });
    own.into_iter()
        .chain(groups)
        .enumerate()
        .map(|(index, (text, detail))| line(index, text, detail, cx))
        .collect()
}

/// The groups with a problem. Groups with the same problem share one line, because one lost connection reaches all of them.
fn by_fault(groups: &[GroupView]) -> Vec<(&Fault, Vec<&GroupView>)> {
    let mut problems: Vec<(&Fault, Vec<&GroupView>)> = Vec::new();
    for group in groups {
        let Some(fault) = &group.fault else { continue };
        match problems.iter_mut().find(|(other, _)| *other == fault) {
            Some((_, groups)) => groups.push(group),
            None => problems.push((fault, vec![group])),
        }
    }
    problems
}

fn line(index: usize, text: String, detail: Option<String>, cx: &App) -> AnyElement {
    let colors = theme(cx);
    let spoken = match &detail {
        Some(detail) => format!("{text} {detail}"),
        None => text.clone(),
    };
    silent_news(("trouble", index), spoken.into())
        .debug_selector(move || format!("trouble-{index}"))
        .flex()
        .flex_none()
        .items_center()
        .gap(u(8.0))
        .px(u(20.0))
        .py(u(8.0))
        .min_h(u(44.0))
        .border_b_1()
        .border_color(colors.rule)
        .child(icon(Icon::Warning).text_color(colors.problem))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(u(16.0))
                .child(div().min_w_0().child(text))
                .children(
                    detail.map(|detail| div().note().text_color(colors.text_2).child(detail)),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::Example;

    #[test]
    fn groups_with_the_same_problem_share_a_line() {
        let mut groups = Example::groups();
        assert!(by_fault(&groups).is_empty());
        let first = groups[0].clone();
        groups.push(first);
        groups[0].fault = Some(Fault::Unreachable);
        groups[1].fault = Some(Fault::Untrusted);
        groups[2].fault = Some(Fault::Unreachable);
        let problems = by_fault(&groups);
        let sizes: Vec<usize> = problems.iter().map(|(_, groups)| groups.len()).collect();
        assert_eq!(sizes, [2, 1]);
    }
}
