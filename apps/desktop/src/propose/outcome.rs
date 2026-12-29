//! What leaves each organization with this study, and what everybody gets.

use gpui::{App, Div, ParentElement, Role, SharedString, Stateful, Styled, div, prelude::*};
use guild_app::DraftCheck;

use super::form::{Written, count_of};
use crate::assets::Icon;
use crate::format::count;
use crate::parts::heading::small;
use crate::parts::icon::icon;
use crate::parts::said::said;
use crate::parts::space::{M, S, XL, XS};
use crate::parts::style::{TextStyles, on_first_line};
use crate::texts::{language, propose};
use crate::theme::{theme, u};

/// Size of the point before a line.
const POINT: f32 = 4.0;

/// A name with its lines, each one after a point.
fn list<const N: usize>(
    id: &'static str,
    name: &'static str,
    lines: [&'static str; N],
    cx: &App,
) -> Stateful<Div> {
    let colors = theme(cx);
    let lines = lines.into_iter().enumerate().map(|(index, line)| {
        let point = div().size(u(POINT)).rounded_full().bg(colors.text_3);
        div()
            .id(index)
            .role(Role::ListItem)
            .flex()
            .gap(M)
            .child(on_first_line(point))
            .child(div().flex_1().min_w_0().child(said(line)))
    });
    div().id(id).child(small(name)).child(
        div()
            .id("lines")
            .role(Role::List)
            .aria_label(name)
            .mt(XS)
            .flex()
            .flex_col()
            .gap(XS)
            .children(lines),
    )
}

/// What the study does with the data. The numbers come with the check of the core.
pub fn outcome(written: &Written, check: Option<&DraftCheck>, cx: &App) -> Stateful<Div> {
    let language = language(cx);
    let colors = theme(cx);
    let sends = [
        propose::has(language),
        propose::sent_rows(language, written.row),
        propose::sent_average(language),
    ];
    let gets = [
        propose::group_average(language),
        propose::spread(language),
        propose::organizations(language),
        propose::total_rows(language, written.row),
    ];
    let quiet = |text: String| div().text_color(colors.text_2).child(said(text));
    let known = check.map(|check| {
        let unit = written.time.unit();
        let parts = (check.parts > 0).then(|| propose::each(language, unit, check.parts));
        // Organizations that the study can count on.
        let group = count_of(&written.min_group).unwrap_or_default();
        let group = group.min(check.members);
        let small = (check.is_small && group > 0).then(|| {
            let text = SharedString::from(propose::small(language, count(group)));
            div()
                .flex()
                .gap(S)
                .child(on_first_line(icon(Icon::Info).text_color(colors.text_2)))
                .child(div().flex_1().min_w_0().child(said(text)))
        });
        div()
            .flex()
            .flex_col()
            .gap(S)
            .children(parts.map(quiet))
            .child(quiet(propose::hidden(
                language,
                count(check.min_organizations),
            )))
            .children(small)
    });
    div()
        .id("outcome")
        .role(Role::Group)
        .aria_label(propose::outcome(language))
        .w_full()
        .body()
        .flex()
        .flex_col()
        .gap(XL)
        .child(list("sends", propose::sends(language), sends, cx))
        .child(list("gets", propose::gets(language), gets, cx))
        .children(known)
}
