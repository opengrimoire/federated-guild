//! Who sees what of a study, and what the others can still find out. Each fact has a line that always stays in sight, because the person decides with them. The whole text of a line opens under it.

use gpui::{Context, Role, div, prelude::*};
use guild_app::{Exposure, StudyPage};

use super::part;
use crate::parts::detail::{Detail, paragraphs};
use crate::parts::fold::{Fold, Folds};
use crate::parts::heading::at_line;
use crate::parts::said::said;
use crate::parts::space::{S, XS};
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::{language, study as words};
use crate::theme::{theme, u};

/// A line about who sees what or about what the others can find out. One whole text is open at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// What the server sees.
    Server,
    /// What the organizations of the group see.
    Members,
    /// What the administrator sees.
    Administrator,
    /// One thing that no protection hides.
    Exposure(Exposure),
}

/// A page that shows these lines, and keeps which one is open.
pub trait HasLines: Sized + 'static {
    /// The lines of the page.
    fn lines(&mut self) -> &mut Folds<Seen>;
}

/// A line with its whole text under it when it is the open one. A screen reader gets the whole text without a press.
fn opens<Page: HasLines>(
    fold: Fold,
    key: Seen,
    whole: &Detail,
    lines: &Folds<Seen>,
    cx: &Context<Page>,
) -> Fold {
    let detail = lines.is_open(&key).then(|| {
        paragraphs(whole)
            .max_w(u(PROSE))
            .text_color(theme(cx).text_2)
    });
    fold.described(whole)
        .detail(detail)
        .of(lines)
        .on_press(cx.listener(move |page, event, _, cx| {
            page.lines().press(key, event, cx);
            cx.notify();
        }))
}

/// The part of the page with what the server, the organizations and the administrator see.
pub fn sees<Page: HasLines>(
    study: &StudyPage,
    lines: &Folds<Seen>,
    cx: &Context<Page>,
) -> impl IntoElement + use<Page> {
    let language = language(cx);
    let unit = words::unit_words(language, study.content.row);
    let seers = [
        (
            Seen::Server,
            "server",
            words::server(language),
            words::server_line(language).to_owned(),
            words::server_sees(language),
        ),
        (
            Seen::Members,
            "members",
            words::members(language),
            words::members_line(language, unit),
            words::members_see(language, unit),
        ),
        (
            Seen::Administrator,
            "administrator",
            words::administrator(language),
            words::administrator_line(language).to_owned(),
            words::administrator_sees(language),
        ),
    ];
    let seers = seers.map(|(key, id, who, line, whole)| {
        let fold = Fold::new(id, who).plain().answer(line);
        opens(fold, key, &whole, lines, cx)
    });
    // The one line that says what they do not see names its exception.
    let except = div().mt(S).child(said(words::except_line(language)));
    part("sees", words::sees(language), cx)
        .body()
        .child(at_line().pt(XS).children(seers))
        .child(except)
}

/// The part of the page with what no protection hides.
pub fn exposed<Page: HasLines>(
    study: &StudyPage,
    lines: &Folds<Seen>,
    cx: &Context<Page>,
) -> impl IntoElement + use<Page> {
    let language = language(cx);
    let row = study.content.row;
    let list = study.exposures.iter().enumerate();
    let list = list.map(|(index, exposure)| {
        let line = words::exposure_line(language, *exposure, row);
        let fold = Fold::new("line", line.text).plain();
        // A line that is the whole text has nothing under it.
        let fold = if line.is_whole {
            fold
        } else {
            let whole = words::exposure(language, *exposure, row);
            opens(fold, Seen::Exposure(*exposure), &whole, lines, cx)
        };
        div()
            .id(("exposure", index))
            .role(Role::ListItem)
            .child(fold)
    });
    let name = words::exposed(language);
    part("exposed", name, cx).body().child(
        at_line()
            .pt(XS)
            .id("exposures")
            .role(Role::List)
            .aria_label(name)
            .children(list),
    )
}
