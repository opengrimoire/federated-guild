//! The record of one study: the numbers that left this computer, when, and who sees what of them.

use gpui::{
    App, Context, Entity, EventEmitter, IntoElement, Render, Role, SharedString, Subscription,
    Task, Text, Window, div, prelude::*,
};
use guild_app::{Fault, ProposalId, StudyPage};
use guild_member::SentSum;
use guild_protocol::{Attempt, Sum};

use crate::app::route::{Opens, View};
use crate::format::record_moment;
use crate::parts::button::{Button, Look};
use crate::parts::facts::fact;
use crate::parts::fold::Folds;
use crate::parts::late::Late;
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::space::{L, M, S, XXL};
use crate::parts::style::{PROSE, TextStyles};
use crate::result::{Contents, SaveTable};
use crate::study::{HasLines, Numbers, Seen, border, exposed, people, sees};
use crate::texts::{Language, common, faults, history as words, language, study as study_words};
use crate::theme::{theme, u};
use crate::work::{Desk, Loaded, Work};

/// Width of the column with the time.
const TIME: f32 = 264.0;

/// The record of one study.
pub struct RecordView {
    id: ProposalId,
    asked: Loaded<StudyPage>,
    /// Why the last question got no answer, while the page shows an earlier one.
    stale: Option<Fault>,
    /// The last question. A new one takes its place, so an older answer goes nowhere.
    asking: Option<Task<()>>,
    /// The numbers, and how many sums had left when the page asked for them.
    numbers: Option<(usize, Entity<Numbers>)>,
    save: Option<Entity<SaveTable>>,
    /// The line about who sees what, or about what the others find out, whose whole text is open.
    lines: Folds<Seen>,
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
        desk: &Entity<Desk>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // More numbers can leave while the page is open.
        let changes = cx.observe_in(desk, window, |record, _, window, cx| record.ask(window, cx));
        let mut record = Self {
            id,
            asked: Loaded::Waiting,
            stale: None,
            asking: None,
            numbers: None,
            save: None,
            lines: Folds::default(),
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
            self.save = Some(cx.new(|_| SaveTable::new(id, title, Contents::Sent, Look::Quiet)));
        }
        let numbers = cx.new(|cx| Numbers::sent(id, content, window, cx));
        self.numbers = Some((sent, numbers));
    }

    /// What the study is for, when the person approved it, and its identifier.
    fn about(&self, study: &StudyPage, cx: &App) -> impl IntoElement + use<> {
        let language = language(cx);
        let colors = &theme(cx);
        let purpose = &study.content.purpose;
        let purpose = (!purpose.is_empty()).then(|| {
            let purpose = Text::new("purpose".into(), purpose.clone().into());
            fact(
                words::purpose(language),
                div().max_w(u(PROSE)).child(purpose),
                colors,
            )
        });
        let approved = study.approved.map(|moment| {
            fact(
                words::approved(language),
                said(record_moment(language, moment)),
                colors,
            )
        });
        let identifier = Text::new("identifier".into(), self.id.to_string().into());
        let identifier = fact(study_words::identifier(language), identifier, colors);
        let list = [purpose, approved, Some(identifier)].into_iter().flatten();
        div().children(list.map(|fact| div().mt(S).child(fact)))
    }

    /// Everything that left, before its protection.
    fn left(&self, study: &StudyPage, cx: &App) -> impl IntoElement + use<> {
        let language = language(cx);
        let part = border("left", words::left_title(language), cx).body();
        if study.sent.is_empty() {
            return part.child(said(words::none(language)));
        }
        let lines = study.sent.iter().enumerate();
        let lines = lines.map(|(index, sent)| sum(index, *sent, language, cx));
        let list = div()
            .id("sums")
            .role(Role::List)
            .aria_label(words::left_title(language))
            .children(lines);
        let protected = div()
            .mt(L)
            .max_w(u(PROSE))
            .child(said(words::protected(language).in_sight()));
        let save = self.save.clone();
        let save = save.map(|save| div().mt(L).flex().justify_end().child(save));
        let numbers = self.numbers.as_ref().map(|(_, numbers)| numbers.clone());
        part.child(list)
            .child(protected)
            .children(save)
            .children(numbers)
    }

    /// What the page shows before the study is here.
    fn nothing(&self, cx: &Context<Self>) -> gpui::Div {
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

/// One sum that left: when, what, and how many numbers.
fn sum(index: usize, sent: SentSum, language: Language, cx: &App) -> impl IntoElement + use<> {
    let colors = theme(cx);
    let what = match sent.sum {
        Sum::Counts => words::counts(language),
        Sum::Values => words::values(language),
    };
    let what: SharedString = match sent.attempt {
        Attempt::First => what.into(),
        Attempt::Second => words::again(language, what).into(),
    };
    let numbers = words::numbers(language, sent.count);
    div()
        .id(("sum", index))
        .role(Role::ListItem)
        .flex()
        .flex_wrap()
        .gap_x(XXL)
        .py(S)
        .border_b_1()
        .border_color(colors.rule)
        .child(
            div()
                .flex_basis(u(TIME))
                .min_w_0()
                .text_color(colors.text_2)
                .child(said(record_moment(language, sent.moment))),
        )
        .child(
            div()
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .flex_basis(u(TIME))
                .min_w_0()
                .child(said(what)),
        )
        .child(div().numbers().child(said(numbers)))
}

impl Render for RecordView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(study) = self.asked.ready() else {
            return self.nothing(cx);
        };
        let language = language(cx);
        let id = self.id;
        let look = Button::new("look-at-study", words::study(language))
            .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(View::Study(id)))));
        let stale = self.stale.as_ref().map(|fault| {
            let text = faults::fault(language, fault);
            div()
                .mt(M)
                .max_w(u(PROSE))
                .child(problem(text.in_sight(), cx))
        });
        div()
            .child(div().body().child(self.about(study, cx)))
            .child(div().mt(L).flex().child(look))
            .children(stale)
            .child(self.left(study, cx))
            .child(sees(study, &self.lines, cx))
            .child(exposed(study, &self.lines, cx))
            .child(people(study, cx))
    }
}
