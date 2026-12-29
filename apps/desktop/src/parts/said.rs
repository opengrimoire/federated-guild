//! A text of a page that a screen reader finds too.

use gpui::{ElementId, SharedString, Text};

/// Shows a text and gives it to a screen reader. A plain string is only there for the eyes, so every text that no control, heading or news already says needs this. The text is also the identity, so two equal ones need parents with different identities.
pub fn said(text: impl Into<SharedString>) -> Text {
    let text = text.into();
    Text::new(ElementId::Name(text.clone()), text)
}
