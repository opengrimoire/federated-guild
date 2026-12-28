//! A text that a person takes to another place, with a button to copy it.

use gpui::{
    ClipboardItem, Context, Entity, EventEmitter, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*,
};

use crate::parts::button::Button;
use crate::parts::field::{Field, FieldEvent, Lines, TextField};
use crate::parts::news::news;
use crate::parts::recent::Recent;
use crate::parts::style::TextStyles;
use crate::texts::{Language, common, language};
use crate::theme::{theme, u};

/// Rows of the text before it scrolls inside.
const ROWS: u16 = 8;

/// The text is in the clipboard, by the button or by the keyboard.
pub struct Copied;

/// The name of the text. The language can change while it is there.
type Label = Box<dyn Fn(Language) -> SharedString>;

/// A text to copy.
pub struct CopyField {
    label: Label,
    text: Entity<Field>,
    copied: Recent,
    _copies: Subscription,
}

impl EventEmitter<Copied> for CopyField {}

impl CopyField {
    pub fn new(
        label: impl Fn(Language) -> SharedString + 'static,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            let mut field = Field::new(Lines::Several, None, window, cx)
                .read_only()
                .rows(1..=ROWS);
            field.set_text(text, cx);
            field
        });
        let copies = cx.subscribe(&field, |this, _, event, cx| {
            if *event == FieldEvent::Copied {
                this.copied(cx);
            }
        });
        Self {
            label: Box::new(label),
            text: field,
            copied: Recent::default(),
            _copies: copies,
        }
    }

    fn copied(&mut self, cx: &mut Context<Self>) {
        self.copied.starts(|field| &mut field.copied, cx);
        cx.emit(Copied);
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let text = self.text.read(cx).text().to_owned();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied(cx);
    }
}

impl Focusable for CopyField {
    fn focus_handle(&self, cx: &gpui::App) -> gpui::FocusHandle {
        self.text.focus_handle(cx)
    }
}

impl Render for CopyField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let copied = self
            .copied
            .is_shown()
            .then(|| common::copied(language).into());
        div()
            .flex()
            .flex_col()
            .gap(u(8.0))
            .w_full()
            .child(TextField::new(&self.text, (self.label)(language)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(u(12.0))
                    .child(
                        Button::new("copy", common::copy(language))
                            .on_press(cx.listener(|this, _, _, cx| this.copy(cx))),
                    )
                    .child(news("copied", copied).note().text_color(theme(cx).text_2)),
            )
    }
}
