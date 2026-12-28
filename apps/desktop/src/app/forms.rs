//! The forms that a person can leave and find again.

use gpui::{AppContext, Context, Entity, Subscription, Window};
use guild_app::Fault;

use super::Shell;
use super::route::View;
use crate::copies::RestoreForm;
use crate::groups::{CreateForm, Entered, JoinForm};
use crate::work::Loaded;

/// Each form begins when the page shows it for the first time.
#[derive(Default)]
pub struct Forms {
    pub join: Option<Entity<JoinForm>>,
    pub create: Option<Entity<CreateForm>>,
    pub restore: Option<Entity<RestoreForm>>,
    entered: Option<Subscription>,
    created: Option<Subscription>,
}

/// Whether a copy can take the place of data with this fault.
fn can_restore(fault: &Fault) -> bool {
    matches!(
        fault,
        Fault::KeyMissing | Fault::WrongKey | Fault::DamagedData
    )
}

impl Shell {
    /// Whether the page shows the three ways to begin.
    pub(super) fn is_at_start(&self, cx: &Context<Self>) -> bool {
        let overview = self.desk.read(cx).overview().ready();
        self.route.view() == View::Studies
            && overview.is_some_and(|overview| overview.groups.is_empty())
    }

    /// Makes the forms that the page shows, and drops the key of a copy when the page does not show it.
    pub(super) fn prepare_forms(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_at_start = self.is_at_start(cx);
        if is_at_start || self.route.view() == View::Join {
            self.join_form(window, cx);
        }
        if self.route.view() == View::Create && self.forms.create.is_none() {
            let form = cx.new(|cx| CreateForm::new(window, cx));
            self.forms.created =
                Some(
                    cx.subscribe_in(&form, window, |shell, _, _: &Entered, window, cx| {
                        (shell.forms.create, shell.forms.created) = (None, None);
                        shell.entered(window, cx);
                    }),
                );
            self.forms.create = Some(form);
        }
        let (is_lost, is_known) = match self.desk.read(cx).overview() {
            Loaded::Fault(fault) => (can_restore(fault), true),
            Loaded::Ready(_) => (false, true),
            Loaded::Waiting => (false, false),
        };
        if is_at_start || is_lost {
            self.restore_form(window, cx);
        } else if let Some(form) = &self.forms.restore
            && is_known
            && !form.read(cx).is_running()
        {
            self.forms.restore = None;
        }
    }

    /// The form of an invitation.
    pub fn join_form(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<JoinForm> {
        if let Some(form) = &self.forms.join {
            return form.clone();
        }
        let form = cx.new(|cx| JoinForm::new(window, cx));
        self.forms.entered =
            Some(
                cx.subscribe_in(&form, window, |shell, _, _: &Entered, window, cx| {
                    (shell.forms.join, shell.forms.entered) = (None, None);
                    shell.entered(window, cx);
                }),
            );
        self.forms.join = Some(form.clone());
        form
    }

    /// The form of a copy.
    pub fn restore_form(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<RestoreForm> {
        let desk = self.desk.clone();
        let form = self
            .forms
            .restore
            .get_or_insert_with(|| cx.new(|cx| RestoreForm::new(desk, window, cx)));
        form.clone()
    }

    /// Shows the groups after the organization got into one, if the person still waits for it.
    fn entered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.route.view() {
            View::Join | View::Create => self.route.finish(View::Groups),
            View::Studies => {
                self.route.open(View::Groups);
            }
            _ => return,
        }
        window.focus(&self.focus, cx);
        super::moved(cx);
    }
}
