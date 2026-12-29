//! The names of organizations in columns.

use gpui::{IntoElement, ParentElement, Role, Styled, div, prelude::*};

use crate::format::compare;
use crate::parts::cut::cut;
use crate::texts::{Language, groups};
use crate::theme::u;

/// Width of one name.
const NAME: f32 = 224.0;

/// The names of the organizations, in the order of a dictionary.
pub fn members(names: &[String], language: Language) -> impl IntoElement + use<> {
    let mut names = names.to_vec();
    names.sort_by(|one, other| compare(language, one, other));
    let names = names.into_iter().enumerate().map(|(index, name)| {
        div()
            .id(("member", index))
            .role(Role::ListItem)
            .w(u(NAME))
            .max_w_full()
            .child(cut("name", name))
    });
    div()
        .id("members")
        .role(Role::List)
        .aria_label(groups::organizations(language))
        .flex()
        .flex_wrap()
        .gap_x(u(32.0))
        .gap_y(u(4.0))
        .children(names)
}
