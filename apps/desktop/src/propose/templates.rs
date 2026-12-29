//! The list of the templates.

use gpui::{App, Div, ParentElement, Role, Styled, Window, div, prelude::*};
use guild_app::Template;

use crate::assets::Icon;
use crate::parts::icon::icon;
use crate::parts::row::{BETWEEN, Row, in_line};
use crate::parts::space::L;
use crate::parts::style::TextStyles;
use crate::texts::{language, propose};
use crate::theme::{theme, u};

/// Largest width of the list.
const WIDTH: f32 = 576.0;

/// The templates, each one with the question that it asks. The whole line chooses one.
pub fn templates(
    choose: impl Fn(Template, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> Div {
    let language = language(cx);
    let colors = theme(cx);
    let lines = Template::ALL
        .into_iter()
        .enumerate()
        .map(|(index, template)| {
            let name = propose::templates(language, template);
            let question = propose::start(language, template).map(|start| start.title);
            let spoken = [Some(name), question].into_iter().flatten();
            let choose = choose.clone();
            let texts =
                div().flex_1().min_w_0().child(name).children(
                    question.map(|text| div().note().text_color(colors.text_2).child(text)),
                );
            let line = div()
                .flex()
                .items_center()
                .gap(L)
                .child(texts)
                .child(icon(Icon::Next).text_color(colors.text_2));
            div().id(("line", index)).role(Role::ListItem).child(
                Row::new(("template", index), spoken.collect::<Vec<_>>().join("\n"))
                    .on_press(move |_, window, cx| choose(template, window, cx))
                    .child(line),
            )
        });
    // The texts of the lines stand below the name of the page, and the space of a line is around them.
    in_line(
        div()
            .id("templates")
            .role(Role::List)
            .aria_label(propose::title(language))
            .flex()
            .flex_col()
            .gap(BETWEEN)
            .children(lines),
    )
    .max_w(u(WIDTH))
}
