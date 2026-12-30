//! A long text, which only a part that opens can show.

use gpui::{Div, ParentElement, SharedString, div};

use crate::parts::said::said;
use crate::parts::space::{S, stack};

/// A text that only some people read: the inside of a fold, of a dialog or of a help. Each line of the text is a paragraph.
///
/// Only the parts read its words, so a page cannot put it in sight by accident. `said`, a fact, a marker and a button take a plain text and refuse a detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detail(SharedString);

impl Detail {
    /// A detail with this text.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self(text.into())
    }

    /// This detail with another one as its next paragraph.
    #[must_use]
    pub fn then(self, next: impl Into<Self>) -> Self {
        Self(format!("{}\n{}", self.0, next.into().0).into())
    }

    /// The paragraphs in one line, for a screen reader and for a part that has no room for paragraphs.
    pub(super) fn in_one_line(&self) -> SharedString {
        if self.0.contains('\n') {
            self.0.replace('\n', " ").into()
        } else {
            self.0.clone()
        }
    }

    /// The text for a page that still shows it in sight, in one paragraph. The last milestone of the redesign removes this method, so the build proves that no page uses it.
    pub fn in_sight(&self) -> SharedString {
        self.in_one_line()
    }

    /// The text as the catalog has it.
    #[cfg(test)]
    pub fn words(&self) -> &str {
        &self.0
    }
}

impl From<&'static str> for Detail {
    fn from(text: &'static str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Detail {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<SharedString> for Detail {
    fn from(text: SharedString) -> Self {
        Self::new(text)
    }
}

/// The paragraphs of a detail, which a screen reader finds too. It is for the inside of a fold.
pub fn paragraphs(detail: &Detail) -> Div {
    stack(S).children(detail.0.lines().map(|line| said(line.to_owned())))
}

/// The paragraphs of a detail for the eyes only. It is for a part that gives the text to a screen reader as its description: a dialog and a help.
pub fn seen(detail: &Detail) -> Div {
    stack(S).children(detail.0.lines().map(|line| div().child(line.to_owned())))
}

/// A test reads the words of a detail as it reads a plain text.
#[cfg(test)]
impl std::ops::Deref for Detail {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
impl std::fmt::Display for Detail {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str(&self.0)
    }
}
