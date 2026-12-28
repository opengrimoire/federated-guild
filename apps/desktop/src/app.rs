//! The window and what is always in it.

pub mod choices;

use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*};

use crate::assets::FONT;
use crate::theme::theme;
use crate::work::{Desk, Loaded};

/// The content of the window.
pub struct Shell {
    desk: Entity<Desk>,
    _changes: Subscription,
}

impl Shell {
    /// Opens the data and shows it when it is here.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        choices::follow_system(window);
        let desk = cx.new(Desk::new);
        let changes = cx.observe(&desk, |_, _, cx| cx.notify());
        Self {
            desk,
            _changes: changes,
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        choices::set_sizes(window, cx);
        let overview = self.desk.read(cx).overview();
        let groups = overview.ready().map(|overview| {
            let groups = overview.groups.iter();
            div().children(groups.map(|group| div().child(group.name.clone())))
        });
        let fault = match overview {
            Loaded::Fault(fault) => Some(format!("{fault:?}")),
            Loaded::Waiting | Loaded::Ready(_) => None,
        };
        div()
            .size_full()
            .font_family(FONT)
            .bg(theme(cx).surface)
            .text_color(theme(cx).text)
            .children(groups)
            .children(fault.map(|fault| {
                div()
                    .id("fault")
                    .child(fault)
                    .on_click(cx.listener(|shell, _, _, cx| {
                        shell.desk.update(cx, Desk::try_again);
                    }))
            }))
    }
}
