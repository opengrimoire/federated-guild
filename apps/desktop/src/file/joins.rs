//! The list that joins the texts of a column of the file with what they are in the study.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use gpui::{
    App, Context, Div, Entity, FocusHandle, Role, SharedString, Window, div, prelude::*, relative,
};
use guild_app::{Answer, FileView};
use guild_data::{ColumnRef, Finding, Keep, SegmentLink};
use guild_study::{Level, Study};

use super::FilePage;
use super::findings::{Found, Place};
use crate::format::count;
use crate::parts::button::Button;
use crate::parts::cut::cut;
use crate::parts::options::Choice;
use crate::parts::select::{SMALL_WIDTH, Select};
use crate::parts::space::{L, M, S, XS};
use crate::parts::style::TextStyles;
use crate::texts::{Language, file, language};
use crate::theme::{theme, u};

/// The lines on the screen before the person asks for more.
const STEP: usize = 20;
/// The largest width of a list.
pub const WIDTH: f32 = 576.0;
/// The width of the number of rows.
const ROWS: f32 = 56.0;
/// The part of the width that the choice has.
const CHOICE: f32 = 0.5;
/// The smallest width of a text of the file. In a narrower place the choice goes below its text.
const TEXT: f32 = 96.0;

/// One list of texts. Another column gives another list.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    /// The texts of the column that has the categories of one list of the study.
    Segment {
        /// The identifier of the list of the study.
        segment: String,
        column: ColumnRef,
    },
    /// The texts of a column by which the person leaves out rows.
    Filter(ColumnRef),
}

/// What a text of the file is in the study.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Is {
    /// A category of the study, by its identifier.
    Level(String),
    /// The rows with the text count.
    Kept,
    /// The rows with the text do not count.
    LeftOut,
}

/// The texts of one list that have an answer.
enum Known<'a> {
    Levels {
        texts: &'a BTreeMap<String, Option<String>>,
        levels: &'a [Level],
    },
    Keeps(&'a BTreeMap<String, Keep>),
}

impl Known<'_> {
    fn texts(&self) -> Vec<&str> {
        match self {
            Self::Levels { texts, .. } => texts.keys().map(String::as_str).collect(),
            Self::Keeps(texts) => texts.keys().map(String::as_str).collect(),
        }
    }

    /// The answer for a text. A category that the study does not have any more is no answer.
    fn value(&self, text: &str) -> Option<Is> {
        match self {
            Self::Levels { texts, levels } => match texts.get(text)? {
                Some(id) => {
                    (levels.iter().any(|level| &level.id == id)).then(|| Is::Level(id.clone()))
                }
                None => Some(Is::LeftOut),
            },
            Self::Keeps(texts) => Some(match texts.get(text)? {
                Keep::Keep => Is::Kept,
                Keep::LeaveOut => Is::LeftOut,
            }),
        }
    }

    fn choices(&self, language: Language) -> Vec<Choice<Is>> {
        let leave_out = Choice::new(Is::LeftOut, file::leave_text_out(language));
        match self {
            Self::Levels { levels, .. } => {
                let levels = levels
                    .iter()
                    .map(|level| Choice::new(Is::Level(level.id.clone()), level.label.clone()));
                levels.chain([leave_out]).collect()
            }
            Self::Keeps(_) => vec![Choice::new(Is::Kept, file::keep_text(language)), leave_out],
        }
    }
}

impl Of {
    /// Every list that the file has now.
    fn all(file: &FileView) -> impl Iterator<Item = Self> {
        let segments = file.mapping.segments.iter().filter_map(|(id, link)| {
            let SegmentLink::Column { column, .. } = link else {
                return None;
            };
            Some(Self::Segment {
                segment: id.clone(),
                column: column.clone(),
            })
        });
        let filters = file.mapping.filters.iter();
        segments.chain(filters.map(|filter| Self::Filter(filter.column.clone())))
    }

    /// The part of the page that has the list.
    pub fn place(&self) -> Place {
        match self {
            Self::Segment { segment, .. } => Place::Segment(segment.clone()),
            Self::Filter(_) => Place::Rows,
        }
    }

    /// The texts with an answer, if the file still reads the list from the same column. Without the study, no text is a category.
    fn known<'a>(&self, file: &'a FileView, study: Option<&'a Study>) -> Option<Known<'a>> {
        match self {
            Self::Segment { segment, column } => {
                let SegmentLink::Column { column: now, texts } =
                    file.mapping.segments.get(segment)?
                else {
                    return None;
                };
                let mut lists = study.iter().flat_map(|study| &study.segments);
                let asked = lists.find(|asked| &asked.id == segment);
                (now == column).then_some(Known::Levels {
                    texts,
                    levels: asked
                        .map(|asked| asked.levels.as_slice())
                        .unwrap_or_default(),
                })
            }
            Self::Filter(column) => {
                let mut filters = file.mapping.filters.iter();
                let filter = filters.find(|filter| &filter.column == column)?;
                Some(Known::Keeps(&filter.texts))
            }
        }
    }

    /// The texts without an answer that the core names, the ones with more rows first, and how many texts have no answer. The core names only the first ones of many.
    pub fn open<'a>(&self, file: &'a FileView) -> (&'a [(String, usize)], usize) {
        let open = file
            .findings
            .iter()
            .find_map(|view| match (&view.finding, self) {
                (
                    Finding::UnknownTexts {
                        segment: of,
                        texts,
                        count,
                    },
                    Self::Segment { segment, .. },
                ) if of == segment => Some((texts.as_slice(), *count)),
                (
                    Finding::UnknownFilterTexts {
                        column: of,
                        texts,
                        count,
                    },
                    Self::Filter(column),
                ) if of == column => Some((texts.as_slice(), *count)),
                _ => None,
            });
        open.unwrap_or_default()
    }

    /// The answer that says what some texts are. A file that reads the list from another column gets no answer, because the texts are not its texts.
    pub fn answer(
        &self,
        file: &FileView,
        texts: impl IntoIterator<Item = (String, Is)>,
    ) -> Option<Answer> {
        match self {
            Self::Segment { segment, column } => {
                let SegmentLink::Column {
                    column: now,
                    texts: known,
                } = file.mapping.segments.get(segment)?
                else {
                    return None;
                };
                if now != column {
                    return None;
                }
                let mut all = known.clone();
                for (text, is) in texts {
                    let level = match is {
                        Is::Level(level) => Some(level),
                        Is::LeftOut => None,
                        Is::Kept => return None,
                    };
                    all.insert(text, level);
                }
                Some(Answer::Segment {
                    segment: segment.clone(),
                    source: Some(SegmentLink::Column {
                        column: column.clone(),
                        texts: all,
                    }),
                })
            }
            Self::Filter(column) => {
                let mut filters = file.mapping.filters.clone();
                let filter = filters.iter_mut().find(|filter| &filter.column == column)?;
                for (text, is) in texts {
                    let keep = match is {
                        Is::Kept => Keep::Keep,
                        Is::LeftOut => Keep::LeaveOut,
                        Is::Level(_) => return None,
                    };
                    filter.texts.insert(text, keep);
                }
                Some(Answer::Filters { filters })
            }
        }
    }

    /// The first text without an answer that the core names.
    pub fn first_open(&self, file: &FileView) -> Option<String> {
        let (texts, _) = self.open(file);
        texts.first().map(|(text, _)| text.clone())
    }

    /// The answer that leaves out every text without an answer that the core names.
    pub fn leave_out(&self, file: &FileView) -> Option<Answer> {
        let (texts, _) = self.open(file);
        if texts.is_empty() {
            return None;
        }
        let texts = texts.iter().map(|(text, _)| (text.clone(), Is::LeftOut));
        self.answer(file, texts)
    }
}

/// The texts of one list, as the person sees them.
#[derive(Default)]
struct Lines {
    /// The texts in the order in which they came. An answer does not move its line.
    order: Vec<SharedString>,
    /// The rows of the texts that had no answer when they came.
    counts: HashMap<SharedString, usize>,
}

/// What the page remembers about one list.
struct List {
    lines: Lines,
    /// How many lines the person sees at most.
    shown: usize,
    /// The first line that came when the person asked for more. It has the focus then, so the next control is its choice.
    fresh: Option<usize>,
    focus: FocusHandle,
    /// A text of the list needed an answer at some time. Such a list stays in sight, so the last answer does not take the list away from the person.
    was_asked: bool,
    /// The person opened a list that needed no answer.
    is_open: bool,
}

impl List {
    fn new(focus: FocusHandle) -> Self {
        Self {
            lines: Lines::default(),
            shown: STEP,
            fresh: None,
            focus,
            was_asked: false,
            is_open: false,
        }
    }
}

impl Lines {
    /// Takes the texts of a newer view of the file. A text has one line, also when the core says it twice.
    fn follow(&mut self, known: &[&str], open: &[(String, usize)]) {
        let open_texts = open.iter().map(|(text, _)| text.as_str());
        let texts = || open_texts.clone().chain(known.iter().copied());
        let now: HashSet<&str> = texts().collect();
        self.order.retain(|text| now.contains(text.as_ref()));
        self.counts.retain(|text, _| now.contains(text.as_ref()));
        for (text, rows) in open {
            self.counts.insert(text.clone().into(), *rows);
        }
        let new: Vec<SharedString> = {
            let mut has: HashSet<&str> = self.order.iter().map(AsRef::as_ref).collect();
            let new = texts().filter(|text| has.insert(text));
            new.map(|text| text.to_owned().into()).collect()
        };
        self.order.extend(new);
    }
}

/// What the page remembers about every list of texts of the file.
#[derive(Default)]
pub struct Lists(BTreeMap<Of, List>);

impl Lists {
    /// Takes a newer view of the file. A list that the file does not have any more goes away.
    pub fn follow(&mut self, file: &FileView, cx: &mut App) {
        let mut before = std::mem::take(&mut self.0);
        for of in Of::all(file) {
            let Some(known) = of.known(file, None) else {
                continue;
            };
            let mut list = before
                .remove(&of)
                .unwrap_or_else(|| List::new(cx.focus_handle()));
            let (open, count) = of.open(file);
            list.lines.follow(&known.texts(), open);
            list.was_asked |= count > 0;
            self.0.insert(of, list);
        }
    }
}

impl FilePage {
    /// Whether a list that never needed an answer is open. A list that needed one is always in sight and has no answer here.
    pub(super) fn folded_list(&self, of: &Of) -> Option<bool> {
        let list = self.lists.0.get(of)?;
        (!list.was_asked).then_some(list.is_open)
    }

    /// Opens or closes a list that needed no answer.
    pub(super) fn fold_list(&mut self, of: &Of, cx: &mut Context<Self>) {
        if let Some(list) = self.lists.0.get_mut(of) {
            list.is_open = !list.is_open;
            cx.notify();
        }
    }

    /// Shows more lines of a list. The focus goes to the first new line.
    fn show_more(&mut self, of: &Of, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(list) = self.lists.0.get_mut(of) {
            list.fresh = Some(list.shown);
            list.shown += STEP;
            window.focus(&list.focus, cx);
            cx.notify();
        }
    }
}

/// The lines of one list, with the choice of each text.
pub fn joined(
    of: &Of,
    name: impl Into<SharedString>,
    found: &Found,
    page: &FilePage,
    entity: &Entity<FilePage>,
    cx: &App,
) -> Option<Div> {
    let list = page.lists.0.get(of)?;
    let known = of.known(found.file, Some(found.study))?;
    let Lines { order, counts } = &list.lines;
    if order.is_empty() {
        return None;
    }
    let language = language(cx);
    let colors = theme(cx);
    let choices = known.choices(language);
    let has_rows = !counts.is_empty();
    let columns = if has_rows { 3 } else { 2 };
    let line = |row: usize| {
        div()
            .id(("line", row))
            .role(Role::Row)
            .aria_row_index(row)
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(L)
            .gap_y(XS)
            .min_w_0()
            .border_b_1()
    };
    let head = |column: usize, text: &'static str| {
        div()
            .id(("head", column))
            .role(Role::ColumnHeader)
            .aria_label(text)
            .aria_row_index(0_usize)
            .aria_column_index(column)
            .min_w_0()
            .child(text)
    };
    let heads = line(0)
        .items_end()
        .pb(XS)
        .border_color(colors.rule_strong)
        .note()
        .text_color(colors.text_2)
        .child(head(0, file::in_file(language)).flex_1().min_w(u(TEXT)))
        .when(has_rows, |heads| {
            let rows = head(1, file::text_rows(language));
            heads.child(rows.flex_none().w(u(ROWS)).text_right())
        })
        .child(
            head(columns - 1, file::in_study(language))
                .flex_none()
                .w(relative(CHOICE))
                .min_w(u(SMALL_WIDTH)),
        );
    let empty: SharedString = file::empty(language).into();
    let of = Rc::new(of.clone());
    let lines = order.iter().take(list.shown).enumerate();
    let lines = lines.map(|(at, text)| {
        let row = at + 1;
        let is_empty = text.is_empty();
        let said = if is_empty { &empty } else { text };
        let rows = counts.get(text).map(|rows| count(*rows));
        let (page, of, written) = (entity.clone(), of.clone(), text.clone());
        let choice = Select::new("choice", said.clone(), choices.clone(), known.value(text))
            .small()
            .empty(file::choose(language))
            .on_choose(move |is: &Is, window, cx| {
                let (of, texts) = (of.clone(), [(written.to_string(), is.clone())]);
                page.update(cx, |page, cx| {
                    page.answer(move |file| of.answer(file, texts), window, cx);
                });
            });
        line(row)
            .py(XS)
            .border_color(colors.rule)
            .when(list.fresh == Some(at), |line| line.track_focus(&list.focus))
            .child(
                div()
                    .id("text")
                    .role(Role::RowHeader)
                    .aria_label(said.clone())
                    .aria_row_index(row)
                    .aria_column_index(0_usize)
                    .flex_1()
                    .min_w(u(TEXT))
                    .when(is_empty, |cell| cell.text_color(colors.text_2))
                    .child(cut("written", said.clone())),
            )
            .when(has_rows, |line| {
                let rows: SharedString = rows.unwrap_or_default().into();
                line.child(
                    div()
                        .id("rows")
                        .role(Role::Cell)
                        .aria_label(rows.clone())
                        .aria_row_index(row)
                        .aria_column_index(1_usize)
                        .flex_none()
                        .w(u(ROWS))
                        .text_right()
                        .numbers()
                        .child(rows),
                )
            })
            .child(
                div()
                    .id("is")
                    .role(Role::Cell)
                    .aria_row_index(row)
                    .aria_column_index(columns - 1)
                    .flex_none()
                    .w(relative(CHOICE))
                    .min_w(u(SMALL_WIDTH))
                    .child(choice),
            )
    });
    let shown = order.len().min(list.shown);
    let table = div()
        .id("texts")
        .role(Role::Table)
        .aria_label(name.into())
        .aria_row_count(shown + 1)
        .aria_column_count(columns)
        .body()
        .child(heads)
        .children(lines);
    let more = (order.len() > list.shown).then(|| {
        let (page, of) = (entity.clone(), of.clone());
        Button::new("more", file::more(language)).on_press(move |_, window, cx| {
            page.update(cx, |page, cx| page.show_more(&of, window, cx));
        })
    });
    let (_, open) = of.open(found.file);
    let leave = (open > 1).then(|| {
        let (page, of) = (entity.clone(), of.clone());
        Button::new("leave", file::leave_others(language)).on_press(move |_, window, cx| {
            let of = Of::clone(&of);
            page.update(cx, |page, cx| page.leave_others(of, window, cx));
        })
    });
    let has_buttons = more.is_some() || leave.is_some();
    let buttons = has_buttons.then(|| {
        div()
            .mt(M)
            .flex()
            .flex_wrap()
            .gap(S)
            .children(more)
            .children(leave)
    });
    Some(div().max_w(u(WIDTH)).child(table).children(buttons))
}

#[cfg(test)]
mod tests {
    use guild_app::examples::OpenFile;

    use super::*;
    use crate::scenes::{Example, SALES, sales};

    fn open(texts: &[(&str, usize)]) -> Vec<(String, usize)> {
        let texts = texts.iter();
        texts
            .map(|(text, rows)| ((*text).to_owned(), *rows))
            .collect()
    }

    fn order(lines: &Lines) -> Vec<&str> {
        lines.order.iter().map(AsRef::as_ref).collect()
    }

    /// The file of the example, in which one text of the column of the categories has no answer.
    fn file() -> OpenFile {
        OpenFile::open(Example::undecided(), Example::asked(), SALES, sales(), 1).unwrap()
    }

    fn kinds(file: &FileView) -> Of {
        let link = file.mapping.segments.get("kind");
        let Some(SegmentLink::Column { column, .. }) = link else {
            panic!("no column in {link:?}");
        };
        Of::Segment {
            segment: "kind".to_owned(),
            column: column.clone(),
        }
    }

    #[test]
    fn an_answer_does_not_move_the_line_of_its_text() {
        let mut lines = Lines::default();
        lines.follow(&["Norte"], &open(&[("Sur", 40), ("Este", 2)]));
        assert_eq!(order(&lines), ["Sur", "Este", "Norte"]);
        // The person answers for the first text, and the core names another one.
        lines.follow(&["Norte", "Sur"], &open(&[("Este", 2), ("Oeste", 1)]));
        assert_eq!(order(&lines), ["Sur", "Este", "Norte", "Oeste"]);
        // The rows of a text stay after its answer.
        assert_eq!(lines.counts.get("Sur"), Some(&40));
        assert_eq!(lines.counts.get("Norte"), None);
    }

    #[test]
    fn a_text_has_one_line_also_when_the_core_says_it_twice() {
        let mut lines = Lines::default();
        // The study does not have the category of this text any more, so the text has an answer and is open.
        lines.follow(&["Sur", ""], &open(&[("Sur", 3), ("Sur", 3)]));
        assert_eq!(order(&lines), ["Sur", ""]);
    }

    #[test]
    fn a_text_that_the_file_does_not_have_any_more_has_no_line() {
        let mut lines = Lines::default();
        lines.follow(&["Norte"], &open(&[("Sur", 40)]));
        lines.follow(&["Norte"], &[]);
        assert_eq!(order(&lines), ["Norte"]);
        assert!(lines.counts.is_empty());
    }

    #[test]
    fn the_list_of_the_example_has_the_known_and_the_new_text() {
        let view = file().view();
        let of = kinds(&view);
        let (open, count) = of.open(&view);
        assert_eq!((open, count), (&[("Bebidas".to_owned(), 48)][..], 1));
        let study = Example::asked();
        let known = of.known(&view, Some(&study)).unwrap();
        assert_eq!(known.texts(), ["Alimentos"]);
        assert_eq!(known.value("Alimentos"), Some(Is::Level("food".to_owned())));
        assert_eq!(known.value("Bebidas"), None);
    }

    #[test]
    fn a_category_that_the_study_does_not_have_is_no_answer() {
        let view = file().view();
        let of = kinds(&view);
        let mut study = Example::asked();
        study.segments[0].levels.retain(|level| level.id != "food");
        let known = of.known(&view, Some(&study)).unwrap();
        assert_eq!(known.value("Alimentos"), None);
        let labels: Vec<_> = known.choices(Language::En).into_iter().collect();
        assert_eq!(labels.len(), study.segments[0].levels.len() + 1);
    }

    #[test]
    fn an_answer_keeps_the_answers_before() {
        let mut file = file();
        let view = file.view();
        let of = kinds(&view);
        let answer = of.answer(&view, [("Bebidas".to_owned(), Is::LeftOut)]);
        let view = file.answer(view.revision, answer.unwrap(), 2).unwrap();
        let known = of.known(&view, None).unwrap();
        assert_eq!(known.texts(), ["Alimentos", "Bebidas"]);
        assert_eq!(known.value("Bebidas"), Some(Is::LeftOut));
        assert_eq!(of.open(&view), (&[][..], 0));
        assert_eq!(of.leave_out(&view), None);
    }

    #[test]
    fn the_texts_of_another_column_get_no_answer() {
        // A choice can wait while the person takes another column for the categories. Its text is not a text of that column.
        let view = file().view();
        let Of::Segment { segment, column } = kinds(&view) else {
            unreachable!();
        };
        let other = ColumnRef {
            name: Some("Clientes".to_owned()),
            number: column.number + 2,
        };
        let old = Of::Segment {
            segment,
            column: other.clone(),
        };
        assert_eq!(old.answer(&view, [("36".to_owned(), Is::LeftOut)]), None);
        assert!(old.known(&view, None).is_none());
        // A column by which the person does not leave out rows any more has no texts either.
        let filter = Of::Filter(other);
        assert_eq!(filter.answer(&view, [("36".to_owned(), Is::Kept)]), None);
    }

    #[test]
    fn a_list_takes_only_the_answers_of_its_kind() {
        let view = file().view();
        let of = kinds(&view);
        assert_eq!(of.answer(&view, [("Bebidas".to_owned(), Is::Kept)]), None);
    }
}
