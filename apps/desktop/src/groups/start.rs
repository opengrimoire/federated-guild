//! The page of an organization without a group: joining one, and the two other ways to begin.

use gpui::{App, Div, Entity, ParentElement, Styled, Window, div};

use super::JoinForm;
use crate::app::route::View;
use crate::assets::Icon;
use crate::parts::heading::small;
use crate::parts::icon::icon;
use crate::parts::row::{BETWEEN, Row, in_line};
use crate::parts::said::said;
use crate::parts::space::{L, S, XL, XS, line, stack};
use crate::parts::style::TextStyles;
use crate::texts::{copies, groups, language};
use crate::theme::theme;

/// Joining a group, with the ways of a person without an invitation below it.
pub fn start(
    join: Entity<JoinForm>,
    open: impl Fn(View, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> Div {
    let language = language(cx);
    let colors = theme(cx);
    let way = |id: &'static str, name: &'static str, what: &'static str, view: View| {
        let open = open.clone();
        Row::new(id, format!("{name}\n{what}"))
            .on_press(move |_, window, cx| open(view, window, cx))
            .child(
                line(L)
                    .justify_between()
                    .child(
                        div()
                            .min_w_0()
                            .child(name)
                            .child(div().note().text_color(colors.text_2).child(what)),
                    )
                    .child(icon(Icon::Next).text_color(colors.text_3)),
            )
    };
    let ways = stack(BETWEEN)
        .child(way(
            "open-create",
            groups::create_title(language),
            groups::create_who(language),
            View::Create,
        ))
        .child(way(
            "open-restore",
            copies::go_on(language),
            copies::go_on_with(language),
            View::Restore,
        ));
    stack(XL)
        .body()
        .child(stack(L).child(said(groups::why(language))).child(join))
        .child(
            stack(S)
                .pt(XS)
                .child(small(groups::no_invitation(language)))
                .child(in_line(ways)),
        )
}
