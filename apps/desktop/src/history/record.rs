//! The record of one study: the numbers that left this computer, when, and who sees what of them.

use gpui::{
    App, ClipboardItem, Context, Div, Entity, EventEmitter, IntoElement, Render, Role,
    SharedString, Subscription, Task, Text, Window, div, prelude::*,
};
use guild_app::{Fault, ProposalId, StudyPage};
use guild_member::SentSum;
use guild_protocol::{Attempt, Sum};

use crate::app::route::{Opens, View};
use crate::format::{day, record_moment};
use crate::parts::button::{Button, Look};
use crate::parts::facts::fact;
use crate::parts::fold::{Fold, Folds};
use crate::parts::help::help;
use crate::parts::late::Late;
use crate::parts::page::{Actions, Layout, Page, Side};
use crate::parts::problem::problem;
use crate::parts::recent::Recent;
use crate::parts::said::said;
use crate::parts::space::{L, M, S, XL, XS, line, stack};
use crate::parts::style::{PROSE, TextStyles};
use crate::result::{Contents, SaveTable};
use crate::study::{HasLines, Numbers, Seen, exposed, part, people, people_line, sees};
use crate::texts::{Language, common, faults, history as words, language, study as study_words};
use crate::theme::{theme, u};
use crate::work::{Desk, Loaded, Work};

/// The record of one study.
pub struct RecordView {
    id: ProposalId,
    desk: Entity<Desk>,
    asked: Loaded<StudyPage>,
    /// Why the last question got no answer, while the page shows an earlier one.
    stale: Option<Fault>,
    /// The last question. A new one takes its place, so an older answer goes nowhere.
    asking: Option<Task<()>>,
    /// The numbers, and how many sums had left when the page asked for them.
    numbers: Option<(usize, Entity<Numbers>)>,
    save: Option<Entity<SaveTable>>,
    are_people_open: bool,
    /// The line about who sees what, or about what the others find out, whose whole text is open.
    lines: Folds<Seen>,
    /// The person copied the identifier.
    copied: Recent,
    _changes: Subscription,
}

impl HasLines for RecordView {
    fn lines(&mut self) -> &mut Folds<Seen> {
        &mut self.lines
    }
}

impl EventEmitter<Opens> for RecordView {}

impl RecordView {
    pub fn new(
        id: ProposalId,
        desk: Entity<Desk>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // More numbers can leave while the page is open.
        let changes = cx.observe_in(&desk, window, |record, _, window, cx| {
            record.ask(window, cx)
        });
        let mut record = Self {
            id,
            desk,
            asked: Loaded::Waiting,
            stale: None,
            asking: None,
            numbers: None,
            save: None,
            are_people_open: false,
            lines: Folds::default(),
            copied: Recent::default(),
            _changes: changes,
        };
        record.ask(window, cx);
        record
    }

    /// Asks for the study.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id;
        let answer = cx
            .global::<Work>()
            .run(move |core| async move { core.study(&id).await });
        self.asking = Some(cx.spawn_in(window, async move |record, cx| {
            let answer = answer.await;
            // The page or the window can be closed.
            let _ = record.update_in(cx, |record, window, cx| {
                record.stale = None;
                match answer {
                    Err(fault) if record.asked.ready().is_some() => record.stale = Some(fault),
                    answer => record.asked = answer.into(),
                }
                record.follow(window, cx);
                cx.notify();
            });
        }));
    }

    /// Asks for the numbers when more of them left.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(study) = self.asked.ready() else {
            return;
        };
        let (id, sent) = (self.id, study.sent.len());
        if sent == 0
            || self
                .numbers
                .as_ref()
                .is_some_and(|(known, _)| *known == sent)
        {
            return;
        }
        let content = study.content.clone();
        if self.save.is_none() {
            let title = content.title.clone();
            self.save = Some(cx.new(|_| SaveTable::new(id, title, Contents::Sent)));
        }
        let numbers = cx.new(|cx| Numbers::sent(id, content, window, cx));
        self.numbers = Some((sent, numbers));
    }

    /// The name of the study, which the list of studies knows before the study is here.
    fn title(&self, cx: &App) -> SharedString {
        let known = self.desk.read(cx).study(&self.id);
        let known = known.map(|line| line.title.clone());
        let known = known.or_else(|| Some(self.asked.ready()?.content.title.clone()));
        known.unwrap_or_default().into()
    }

    /// When the person approved the study, and its identifier.
    fn facts(&self, study: &StudyPage, cx: &Context<Self>) -> Div {
        let language = language(cx);
        let colors = &theme(cx);
        let approved = study.approved.map(|moment| {
            fact(
                words::approved(language),
                said(record_moment(language, moment)),
                colors,
            )
        });
        let identifier = self.id.to_string();
        let text = Text::new("identifier".into(), identifier.clone().into());
        let copy = Button::new("copy-identifier", common::copy(language))
            .look(Look::Beside)
            .done(common::copied(language), self.copied.is_shown())
            .on_press(cx.listener(move |record, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(identifier.clone()));
                record.copied.starts(|record| &mut record.copied, cx);
            }));
        let identifier = stack(XS)
            .items_start()
            .child(div().w_full().note().child(text))
            .child(copy);
        stack(M).body().children(approved).child(fact(
            study_words::identifier(language),
            identifier,
            colors,
        ))
    }

    /// Everything that left, before its protection.
    fn left(&self, study: &StudyPage, cx: &App) -> impl IntoElement + use<> {
        let language = language(cx);
        let part = part("left", words::left_title(language), cx).body();
        if study.sent.is_empty() {
            return part.child(said(words::none(language)));
        }
        let lines = study.sent.iter().enumerate();
        let lines = lines.map(|(index, sent)| sum(index, *sent, language, cx));
        let list = stack(M)
            .id("sums")
            .role(Role::List)
            .aria_label(words::left_title(language))
            .children(lines);
        let protected = line(S)
            .mt(XL)
            .child(div().min_w_0().child(said(words::protected_line(language))))
            .child(help("protected", words::protected(language)));
        let numbers = self.numbers.as_ref().map(|(_, numbers)| numbers.clone());
        part.child(list).child(protected).children(numbers)
    }

    /// Who takes part, in one line that opens the names.
    fn people(&self, study: &StudyPage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let language = language(cx);
        let detail = self.are_people_open.then(|| people(study, cx));
        let invited = study.line.invited as usize;
        let fold = Fold::new("people", study_words::people(language))
            .answer(people_line(study, invited, language))
            .detail(detail)
            .on_press(cx.listener(|record, _, _, cx| {
                record.are_people_open = !record.are_people_open;
                cx.notify();
            }));
        div().mt(XL).child(fold)
    }

    /// The side panel: what identifies this record, and what the person can do with it.
    fn side(&self, facts: Option<Div>, cx: &Context<Self>) -> Side {
        let language = language(cx);
        let id = self.id;
        let look = Button::new("look-at-study", words::study(language))
            .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(View::Study(id)))));
        let mut actions = Actions::new().quiet(look);
        if let Some(save) = &self.save {
            actions = actions.main(save.clone());
        }
        Side::new()
            .name(study_words::side_study(language))
            .actions(actions)
            .children(facts)
    }

    /// What the page shows before the study is here.
    fn nothing(&self, cx: &Context<Self>) -> Div {
        let language = language(cx);
        let Loaded::Fault(fault) = &self.asked else {
            let waits = Late::new("record-loading", common::loading(language));
            return div().body().child(waits.in_line());
        };
        let again = faults::is_passing(fault).then(|| {
            let again = Button::new("again", common::try_again(language))
                .on_press(cx.listener(|record, _, window, cx| record.ask(window, cx)));
            div().mt(L).flex().child(again)
        });
        div()
            .body()
            .child(problem(faults::fault(language, fault).in_sight(), cx))
            .children(again)
    }
}

/// One sum that left: what, when, and how many numbers.
fn sum(index: usize, sent: SentSum, language: Language, cx: &App) -> impl IntoElement + use<> {
    let what = match sent.sum {
        Sum::Counts => words::counts(language),
        Sum::Values => words::values(language),
    };
    let what: SharedString = match sent.attempt {
        Attempt::First => what.into(),
        Attempt::Second => words::again(language, what).into(),
    };
    let moment = div()
        .note()
        .text_color(theme(cx).text_2)
        .child(said(record_moment(language, sent.moment)));
    let numbers = words::numbers(language, sent.count);
    line(L)
        .id(("sum", index))
        .role(Role::ListItem)
        .items_start()
        .child(div().flex_1().min_w_0().child(said(what)).child(moment))
        .child(div().flex_none().numbers().child(said(numbers)))
}

impl Render for RecordView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = |main: Div| Page::new(main).back().question(self.title(cx));
        let Some(study) = self.asked.ready() else {
            return frame(self.nothing(cx));
        };
        let language = language(cx);
        let has_side = Layout::in_window(window).has_side_panel();
        let last = study.sent.iter().map(|sent| sent.moment).max();
        let last = last.map(|moment| {
            div()
                .body()
                .text_color(theme(cx).text_2)
                .child(said(words::left_on(language, day(language, moment))))
        });
        let stale = self.stale.as_ref().map(|fault| {
            let text = faults::fault(language, fault);
            div()
                .mt(M)
                .max_w(u(PROSE))
                .child(problem(text.in_sight(), cx))
        });
        let facts = self.facts(study, cx);
        // In one column the numbers come before what identifies the record.
        let (beside, below) = if has_side {
            (Some(facts), None)
        } else {
            (None, Some(facts.mt(XL)))
        };
        let main = div()
            .children(last)
            .children(stale)
            .child(self.left(study, cx))
            .child(self.people(study, cx))
            .child(sees(study, &self.lines, cx))
            .child(exposed(study, &self.lines, cx))
            .children(below);
        frame(main).side(self.side(beside, cx))
    }
}
