//! Creating a group on a server.

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, Window, div,
};
use guild_app::{Fault, NewGroup};
use guild_protocol::limits;

use super::Entered;
use crate::parts::button::{Button, Look};
use crate::parts::doing::Doing;
use crate::parts::field::{Field, FieldEvent, Lines, TextField};
use crate::parts::problem::problem;
use crate::parts::space::{M, XL};
use crate::parts::style::TextStyles;
use crate::texts::{common, faults, groups, language};
use crate::theme::u;

/// Width of the form.
const WIDTH: f32 = 448.0;

/// Asks for what a new group needs.
pub struct CreateForm {
    name: Entity<Field>,
    organization: Entity<Field>,
    server: Entity<Field>,
    code: Entity<Field>,
    creating: Doing,
    _changes: [Subscription; 4],
}

impl EventEmitter<Entered> for CreateForm {}

/// The text of a field, without the spaces around it.
fn written(field: &Entity<Field>, cx: &App) -> String {
    field.read(cx).text().trim().to_owned()
}

impl CreateForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut field = |longest| cx.new(|cx| Field::new(Lines::One, longest, window, cx));
        let name = field(Some(limits::NAME));
        let organization = field(Some(limits::NAME));
        let server = field(None);
        let code = field(None);
        let changes = [&name, &organization, &server, &code].map(|field| {
            cx.subscribe(field, |form, _, event, cx| {
                if matches!(event, FieldEvent::Changed) {
                    form.creating.forget();
                    cx.notify();
                }
            })
        });
        Self {
            name,
            organization,
            server,
            code,
            creating: Doing::default(),
            _changes: changes,
        }
    }

    /// The group, when the form has what it needs.
    fn group(&self, cx: &App) -> Option<NewGroup> {
        let needed = |field| Some(written(field, cx)).filter(|text| !text.is_empty());
        Some(NewGroup {
            server: needed(&self.server)?,
            name: needed(&self.name)?,
            organization: needed(&self.organization),
            code: needed(&self.code),
        })
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(group) = self.group(cx) else {
            return;
        };
        self.creating.starts(
            |form: &mut Self| &mut form.creating,
            |core| async move { core.create_group(group).await },
            |_, _, _, cx| cx.emit(Entered),
            window,
            cx,
        );
    }
}

impl Render for CreateForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let form = cx.weak_entity();
        let field = |field, label: &'static str, note: Option<SharedString>| {
            let form = form.clone();
            TextField::new(field, label)
                .note(note)
                .on_enter(move |window, cx| {
                    // The form is there, because its field has the focus.
                    let _ = form.update(cx, |form, cx| form.create(window, cx));
                })
        };
        let fault = self.creating.fault();
        let text = fault.map(|fault| faults::fault(language, fault));
        // The address has its own field for its problem.
        let (address, other) = match fault {
            Some(Fault::BadAddress) => (text, None),
            _ => (None, text),
        };
        let send = Button::new("create", groups::create(language))
            .look(Look::Main)
            .disabled(self.group(cx).is_none())
            .busy(common::loading(language), self.creating.is_running())
            .on_press(cx.listener(|form, _, window, cx| form.create(window, cx)));
        div()
            .body()
            .flex()
            .flex_col()
            .gap(XL)
            .max_w(u(WIDTH))
            .child(field(&self.name, groups::group_name(language), None))
            .child(field(
                &self.organization,
                groups::own_organization(language),
                Some(groups::own_organization_note(language).into()),
            ))
            .child(
                field(
                    &self.server,
                    groups::address(language),
                    Some(groups::address_note(language).in_sight()),
                )
                .error(address.map(|text| text.in_sight())),
            )
            .child(field(
                &self.code,
                groups::code(language),
                Some(groups::code_note(language).into()),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(M)
                    .child(send)
                    .children(other.map(|text| problem(text.in_sight(), cx))),
            )
    }
}
