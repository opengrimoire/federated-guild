//! The forms that a person can leave and find again.

use gpui::{AppContext, Context, Entity, Subscription, Window};
use guild_app::{Fault, ProposalId};

use super::Shell;
use super::route::{Opens, View};
#[cfg(any(test, feature = "scenes"))]
use crate::app::settings::Settings;
#[cfg(any(test, feature = "scenes"))]
use crate::copies::Copies;
use crate::copies::RestoreForm;
use crate::file::{Connected, FilePage};
use crate::groups::{CreateForm, Entered, GroupsPage, JoinForm};
use crate::work::Loaded;

/// Each form begins when the page shows it for the first time.
#[derive(Default)]
pub struct Forms {
    pub join: Option<Entity<JoinForm>>,
    pub create: Option<Entity<CreateForm>>,
    pub restore: Option<Entity<RestoreForm>>,
    pub groups: Option<Entity<GroupsPage>>,
    /// The page of the file for one study.
    pub file: Option<(ProposalId, Entity<FilePage>)>,
    connected: Option<Subscription>,
    entered: Option<Subscription>,
    created: Option<Subscription>,
    opens: Option<Subscription>,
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
        matches!(self.route.view(), View::Studies | View::Groups)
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
        self.prepare_groups(cx);
        match self.route.view() {
            View::File(study) => {
                self.file_page(study, window, cx);
            }
            _ => (self.forms.file, self.forms.connected) = (None, None),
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

    /// Makes the page of the groups when the person opens it, and drops it when the person leaves.
    fn prepare_groups(&mut self, cx: &mut Context<Self>) {
        let has_groups = match self.desk.read(cx).overview() {
            Loaded::Ready(overview) => !overview.groups.is_empty(),
            Loaded::Waiting => self.forms.groups.is_some(),
            Loaded::Fault(_) => false,
        };
        if self.route.view() != View::Groups || !has_groups {
            (self.forms.groups, self.forms.opens) = (None, None);
        } else if self.forms.groups.is_none() {
            self.groups_page(cx);
        }
    }

    /// The page of the groups.
    pub fn groups_page(&mut self, cx: &mut Context<Self>) -> Entity<GroupsPage> {
        if let Some(page) = &self.forms.groups {
            return page.clone();
        }
        let (desk, copies) = (self.desk.clone(), self.copies.clone());
        let page = cx.new(|_| GroupsPage::new(desk, copies));
        let opens = cx.subscribe(&page, |shell, _, Opens(view), cx| shell.open(*view, cx));
        self.forms.opens = Some(opens);
        self.forms.groups = Some(page.clone());
        page
    }

    /// The page of the file for a study. It is there only while the person is in it. The core keeps the file, so the person finds it again.
    pub fn file_page(
        &mut self,
        study: ProposalId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<FilePage> {
        if let Some((_, page)) = (self.forms.file.as_ref()).filter(|(known, _)| *known == study) {
            return page.clone();
        }
        let page = cx.new(|cx| FilePage::new(study, window, cx));
        let connected =
            cx.subscribe_in(&page, window, move |shell, _, _: &Connected, window, cx| {
                shell.route.finish(View::Study(study));
                window.focus(&shell.focus, cx);
                super::moved(cx);
                cx.notify();
            });
        self.forms.connected = Some(connected);
        self.forms.file = Some((study, page.clone()));
        page
    }

    /// The copy that the person makes.
    #[cfg(any(test, feature = "scenes"))]
    pub fn copies(&self) -> &Entity<Copies> {
        &self.copies
    }

    /// The settings, to show them in a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn settings(&self) -> &Entity<Settings> {
        &self.settings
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
            View::Groups => {}
            _ => return,
        }
        window.focus(&self.focus, cx);
        super::moved(cx);
    }
}
