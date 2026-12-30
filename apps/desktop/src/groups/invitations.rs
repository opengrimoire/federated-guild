//! The organizations that the administrator invited, and the text for each one.

use gpui::{
    AnyElement, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render, Role,
    SharedString, Styled, Subscription, Window, div, prelude::*,
};
use guild_app::GroupId;
use guild_protocol::limits;

use crate::parts::button::{Button, Look};
use crate::parts::copy_field::CopyField;
use crate::parts::cut::cut;
use crate::parts::dialog::text_dialog;
use crate::parts::doing::Doing;
use crate::parts::facts::fact_with_buttons;
use crate::parts::field::{Field, FieldEvent, Lines, TextField};
use crate::parts::focus::{Borrowed, reveal};
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::space::{L, XS, stack};
use crate::parts::style::{LABEL, TextStyles};
use crate::texts::{Language, common, faults, groups, language};
use crate::theme::{theme, u};
use crate::work::Desk;

/// Largest width of the field with its button, and of the list.
const WIDTH: f32 = 448.0;

/// The invitations of one group.
pub struct Invitations {
    group: GroupId,
    desk: Entity<Desk>,
    name: Entity<Field>,
    asking: Doing,
    /// Whether the last request was for a new invitation. A fault of it is about the name in the field.
    is_new: bool,
    /// The text on the screen. The overview never has it, so the app asks for it each time.
    shown: Option<Shown>,
    _change: Subscription,
}

/// The dialog with the text for one organization.
struct Shown {
    organization: SharedString,
    text: Entity<CopyField>,
    focus: Borrowed,
}

impl Invitations {
    pub fn new(
        group: GroupId,
        desk: Entity<Desk>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| Field::new(Lines::One, Some(limits::NAME), window, cx));
        let change = cx.subscribe(&name, |this, _, event, cx| {
            if matches!(event, FieldEvent::Changed) {
                this.asking.forget();
                cx.notify();
            }
        });
        Self {
            group,
            desk,
            name,
            asking: Doing::default(),
            is_new: false,
            shown: None,
            _change: change,
        }
    }

    /// Puts the person in the field for the next organization.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.name.focus_handle(cx), cx);
        reveal(cx);
    }

    /// The name in the field, without the spaces around it.
    fn written(&self, cx: &Context<Self>) -> String {
        self.name.read(cx).text().trim().to_owned()
    }

    /// Makes an invitation for the organization in the field.
    fn invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let organization = self.written(cx);
        if organization.is_empty() || self.asking.is_running() {
            return;
        }
        self.is_new = true;
        let (group, name) = (self.group, organization.clone());
        self.asking.starts(
            |this: &mut Self| &mut this.asking,
            |core| async move { core.invite(&group, &name).await },
            |this, text, window, cx| {
                this.name.update(cx, |name, cx| name.set_text("", cx));
                // After the dialog, the person can write the next name.
                window.focus(&this.name.focus_handle(cx), cx);
                this.show(organization, &text, window, cx);
            },
            window,
            cx,
        );
    }

    /// Asks for the text of an invitation that nobody used yet, and shows it.
    pub fn ask(&mut self, organization: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.asking.is_running() {
            return;
        }
        self.is_new = false;
        let (group, name) = (self.group, organization.clone());
        self.asking.starts(
            |this: &mut Self| &mut this.asking,
            |core| async move { core.invitation(&group, &name).await },
            |this, text, window, cx| this.show(organization, &text, window, cx),
            window,
            cx,
        );
    }

    fn show(
        &mut self,
        organization: String,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = Borrowed::take(window, cx);
        let organization = SharedString::from(organization);
        let name = organization.clone();
        let label = move |language| groups::invitation_for(language, &name).into();
        self.shown = Some(Shown {
            organization,
            text: cx.new(|cx| CopyField::new(label, text, window, cx)),
            focus,
        });
        cx.notify();
    }

    fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(shown) = self.shown.take() {
            shown.focus.give_back(window, cx);
            cx.notify();
        }
    }

    fn dialog(
        &self,
        language: Language,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shown = self.shown.as_ref()?;
        let organization = &shown.organization;
        let content = div()
            .flex()
            .flex_col()
            .gap(L)
            .child(shown.text.clone())
            .child(said(groups::send_note(language, organization).in_sight()));
        let done = Button::new("done", common::done(language))
            .look(Look::Main)
            .on_press(cx.listener(|this, _, window, cx| this.hide(window, cx)));
        let this = cx.weak_entity();
        let hide = move |window: &mut Window, cx: &mut gpui::App| {
            // The dialog is on the page, so the view is there.
            let _ = this.update(cx, |this, cx| this.hide(window, cx));
        };
        Some(text_dialog(
            groups::invitation_for(language, organization),
            shown.focus.handle(),
            content,
            done,
            hide,
            window,
            cx,
        ))
    }

    /// The organizations that did not use their invitation yet.
    fn waiting(&self, language: Language, cx: &Context<Self>) -> Option<AnyElement> {
        let group = self.desk.read(cx).group(&self.group)?;
        if group.invited.is_empty() {
            return None;
        }
        let colors = theme(cx);
        let lines = group.invited.iter().enumerate().map(|(index, name)| {
            let organization = name.clone();
            let show = groups::show(language);
            let spoken = format!("{show}: {}", groups::invitation_for(language, name));
            let button = Button::new(("show", index), show)
                .look(Look::Small)
                .spoken(spoken)
                .on_press(cx.listener(move |this, _, window, cx| {
                    this.ask(organization.clone(), window, cx);
                }));
            div()
                .id(("invited", index))
                .role(Role::ListItem)
                .flex()
                .items_center()
                .justify_between()
                .gap(L)
                .child(cut("name", name.clone()))
                .child(button)
        });
        let list = div()
            .id("not-yet")
            .role(Role::List)
            .aria_label(groups::not_yet(language))
            .max_w(u(WIDTH))
            .flex()
            .flex_col()
            .gap(XS)
            .children(lines);
        let row = fact_with_buttons(groups::not_yet(language), list, &colors);
        Some(row.into_any_element())
    }
}

impl Render for Invitations {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let this = cx.weak_entity();
        let invite = Button::new("invite", groups::invite(language))
            .disabled(self.written(cx).is_empty())
            .busy(common::loading(language), self.asking.is_running())
            .on_press(cx.listener(|this, _, window, cx| this.invite(window, cx)));
        let fault = self.asking.fault();
        let fault = fault.map(|fault| faults::fault(language, fault).in_sight());
        let (of_name, of_list) = if self.is_new {
            (fault, None)
        } else {
            (None, fault)
        };
        let name = TextField::new(&self.name, groups::organization_name(language))
            .beside(LABEL)
            .width(WIDTH)
            .after(invite)
            .error(of_name)
            .on_enter(move |window, cx| {
                // The view is there, because its field has the focus.
                let _ = this.update(cx, |this, cx| this.invite(window, cx));
            });
        stack(L)
            .body()
            .w_full()
            .child(name)
            .children(self.waiting(language, cx))
            .children(of_list.map(|text| problem(text, cx)))
            .children(self.dialog(language, window, cx))
    }
}
