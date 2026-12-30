//! What the page shows while the data is not open, and the problems that the app meets while it works.

use gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement, RenderOnce, Styled, Window, div,
    prelude::*,
};
use guild_app::{Fault, GroupView, Language, Overview};

use crate::assets::Icon;
use crate::copies::RestoreForm;
use crate::format::{list, moment};
use crate::parts::button::{Button, Look, at_edge};
use crate::parts::detail::{Detail, paragraphs};
use crate::parts::fold::Fold;
use crate::parts::help::help;
use crate::parts::icon::icon;
use crate::parts::late::Late;
use crate::parts::news::{news, silent_news};
use crate::parts::page::Page;
use crate::parts::space::{L, M, S, XL, XS, line, stack};
use crate::parts::style::TextStyles;
use crate::texts::{common, faults, language};
use crate::theme::theme;
use crate::work::{Desk, Loaded};

/// The page while there is no data: nothing, a wait, or why the data did not open.
///
/// Every fault has the same layout: what happened, what to do, one main button and the cause for the people who open it.
pub fn without_data(
    desk: &Entity<Desk>,
    restore: Option<&Entity<RestoreForm>>,
    cx: &App,
) -> AnyElement {
    let language = language(cx);
    let state = desk.read(cx);
    let slow = state
        .is_slow()
        .then(|| news("slow", Some(common::slow_keyring(language).into())).max_w_full());
    let Loaded::Fault(fault) = state.overview() else {
        return match slow {
            Some(slow) => Page::new(slow)
                .title(common::opening(language))
                .narrow()
                .into_any_element(),
            None => Late::new("opening", common::opening(language)).into_any_element(),
        };
    };
    let said = faults::fault(language, fault);
    let whole = said.lines();
    let desk = desk.clone();
    let again = Button::new("try-again", common::try_again(language))
        .busy(common::loading(language), state.is_opening())
        .on_press(move |_, _, cx| desk.update(cx, Desk::try_again));
    // A copy can take the place of some lost data, and then its file is the main way on.
    let actions = match restore {
        None => stack(L).items_start().child(again.look(Look::Main)),
        Some(restore) => stack(L)
            .items_start()
            .child(restore.clone())
            .child(at_edge(again.look(Look::Plain))),
    };
    let title = faults::title(language, fault);
    // The title is short, so the cause starts with the whole line.
    let cause = said
        .cause
        .map(|cause| Cause(Detail::new(said.happened).then(cause)));
    let main = stack(L)
        .children(
            said.to_do
                .map(|to_do| silent_news("fault", whole).max_w_full().child(to_do)),
        )
        .child(actions)
        .children(slow)
        .children(cause);
    Page::new(main).title(title).narrow().into_any_element()
}

/// The row that opens the cause of a fault.
#[derive(IntoElement)]
struct Cause(Detail);

impl RenderOnce for Cause {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = window.use_keyed_state("cause-open", cx, |_, _| false);
        let is_open = *open.read(cx);
        Fold::new("cause", faults::why(language(cx)))
            .described(&self.0)
            .detail(is_open.then(|| paragraphs(&self.0)))
            .on_press(move |_, _, cx| {
                open.update(cx, |open, cx| {
                    *open = !*open;
                    cx.notify();
                });
            })
    }
}

/// The problems that go on while the app works. Each one has a line at the top of the page.
pub fn troubles(overview: &Overview, cx: &App) -> Vec<AnyElement> {
    let language = language(cx);
    let own = overview.fault.as_ref();
    let own = own.map(|fault| {
        let said = faults::fault(language, fault);
        (said.lines().to_string(), None, said.cause)
    });
    let groups = by_fault(&overview.groups);
    let groups = groups.into_iter().map(|(fault, groups)| {
        let names: Vec<&str> = groups.iter().map(|group| group.name.as_str()).collect();
        let said = faults::trouble(language, fault);
        let text = common::problem_of(language, list(language, &names), said.lines());
        let mark = if faults::is_passing(fault) {
            Mark::Passing
        } else {
            Mark::Problem
        };
        (text, answers(language, &groups), said.cause, mark)
    });
    let own = own.map(|(text, detail, cause)| (text, detail, cause, Mark::Problem));
    own.into_iter()
        .chain(groups)
        .enumerate()
        .map(|(index, (text, detail, cause, mark))| trouble(index, text, detail, cause, mark, cx))
        .collect()
}

/// How a line looks. A problem that ends without the person is not a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Problem,
    Passing,
}

/// When each server of these groups gave its last answer. One group needs no name, because the line has it.
fn answers(language: Language, groups: &[&GroupView]) -> Option<String> {
    let said = |group: &GroupView| group.answered.map(|answered| moment(language, answered));
    if let [group] = groups {
        return said(group).map(|moment| common::last_answer(language, moment));
    }
    let times = groups.iter().filter_map(|group| {
        said(group).map(|moment| common::problem_of(language, group.name.as_str(), moment))
    });
    let times: Vec<String> = times.collect();
    let times: Vec<&str> = times.iter().map(String::as_str).collect();
    (!times.is_empty()).then(|| common::last_answer(language, list(language, &times)))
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

/// One problem in a line: what happened, the last answer of the server and the mark that opens the cause.
fn trouble(
    index: usize,
    text: String,
    detail: Option<String>,
    cause: Option<Detail>,
    mark: Mark,
    cx: &App,
) -> AnyElement {
    let colors = theme(cx);
    let mark = match mark {
        Mark::Problem => icon(Icon::Warning).text_color(colors.problem),
        Mark::Passing => icon(Icon::Info).text_color(colors.text_2),
    };
    let spoken = match &detail {
        Some(detail) => format!("{text} {detail}"),
        None => text.clone(),
    };
    silent_news(("trouble", index), spoken.into())
        .debug_selector(move || format!("trouble-{index}"))
        .flex()
        .flex_none()
        .items_center()
        .gap(S)
        .px(XL)
        .py(M)
        .border_b_1()
        .border_color(colors.rule)
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(L)
                .child(
                    line(XS)
                        .min_w_0()
                        .child(div().min_w_0().child(text))
                        .children(cause.map(|cause| help(("trouble-cause", index), cause))),
                )
                .children(detail.map(|detail| {
                    div()
                        .min_w_0()
                        .note()
                        .text_color(colors.text_2)
                        .child(detail)
                })),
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

    #[test]
    fn a_line_says_the_last_answer_of_each_server() {
        let mut groups = Example::groups();
        groups[0].answered = Some(1_700_000_000);
        groups[1].answered = None;
        let one = answers(Language::En, &[&groups[0]]).unwrap();
        assert!(!one.contains(&groups[0].name), "{one}");
        assert_eq!(answers(Language::En, &[&groups[1]]), None);
        let known = answers(Language::En, &[&groups[0], &groups[1]]).unwrap();
        assert!(known.contains(&groups[0].name), "{known}");
        assert!(!known.contains(&groups[1].name), "{known}");
        groups[1].answered = Some(1_700_000_600);
        let both = answers(Language::En, &[&groups[0], &groups[1]]).unwrap();
        assert!(both.contains(&groups[1].name), "{both}");
    }

    #[test]
    fn only_a_problem_that_ends_alone_is_not_a_warning() {
        assert!(faults::is_passing(&Fault::Unreachable));
        assert!(faults::is_passing(&Fault::Busy));
        assert!(!faults::is_passing(&Fault::Untrusted));
    }
}
