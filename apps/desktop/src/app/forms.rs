//! The forms that a person can leave and find again.

use gpui::{App, AppContext, Context, Entity, Subscription, Window};
use guild_app::{Fault, GroupId, ProposalId, Template};

use super::Shell;
use super::route::{Opens, View};
#[cfg(any(test, feature = "scenes"))]
use crate::app::settings::Settings;
#[cfg(any(test, feature = "scenes"))]
use crate::copies::Copies;
use crate::copies::RestoreForm;
use crate::file::{Connected, FilePage};
use crate::groups::{CreateForm, Entered, GroupsPage, JoinForm, OpensGroup};
use crate::history::{HistoryPage, RecordView};
use crate::parts::scroll::stop_scrolling;
use crate::propose::{Leaves, ProposePage};
use crate::studies::StudiesPage;
use crate::study::{Decided, StudyView};
use crate::work::Loaded;

/// Each form begins when the page shows it for the first time.
#[derive(Default)]
pub struct Forms {
    pub join: Option<Entity<JoinForm>>,
    pub create: Option<Entity<CreateForm>>,
    pub restore: Option<Entity<RestoreForm>>,
    pub groups: Option<Entity<GroupsPage>>,
    /// The list of the studies, with what it opens.
    pub studies: Option<(Entity<StudiesPage>, [Subscription; 2])>,
    /// The page of the file for one study.
    pub file: Option<(ProposalId, Entity<FilePage>)>,
    /// The page of the study that the person is in, or whose step the person is in.
    pub study: Option<(ProposalId, Entity<StudyView>, [Subscription; 2])>,
    /// The list of the studies that got numbers, with what it opens.
    pub history: Option<(Entity<HistoryPage>, Subscription)>,
    /// The record of the study that the person is in.
    pub record: Option<(ProposalId, Entity<RecordView>, Subscription)>,
    /// The studies that the person writes. Each group has one for each template.
    proposals: Vec<(Entity<ProposePage>, Subscription)>,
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
    /// Whether the page shows how to begin.
    pub(super) fn is_at_start(&self, cx: &Context<Self>) -> bool {
        let overview = self.desk.read(cx).overview().ready();
        matches!(self.route.view(), View::Studies | View::Groups)
            && overview.is_some_and(|overview| overview.groups.is_empty())
    }

    /// Makes the forms that the page shows, and drops the key of a copy when the page does not show it.
    pub(super) fn prepare_forms(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let has_groups = {
            let overview = self.desk.read(cx).overview().ready();
            overview.is_some_and(|overview| !overview.groups.is_empty())
        };
        // A copy never takes the place of data that works. This is also the end of a copy that is in its place.
        if has_groups && self.route.view() == View::Restore {
            self.route.finish(View::Studies);
            window.focus(&self.focus, cx);
            stop_scrolling(cx);
        }
        if (self.is_at_start(cx) || self.route.view() == View::Join) && self.forms.join.is_none() {
            let form = self.join_form(window, cx);
            // The person did not begin with something else.
            if self.focus.is_focused(window) {
                form.update(cx, |form, cx| form.focus(window, cx));
            }
        }
        if self.route.view() == View::Create && self.forms.create.is_none() {
            let form = cx.new(|cx| CreateForm::new(window, cx));
            self.forms.created =
                Some(
                    cx.subscribe_in(&form, window, |shell, _, entered: &Entered, window, cx| {
                        (shell.forms.create, shell.forms.created) = (None, None);
                        shell.entered(*entered, window, cx);
                    }),
                );
            self.forms.create = Some(form);
        }
        self.prepare_lists(cx);
        if let View::Propose {
            group,
            template: Some(template),
        } = self.route.view()
        {
            self.propose_page(group, template, window, cx);
        }
        self.prepare_study(window, cx);
        let (is_lost, is_known) = match self.desk.read(cx).overview() {
            Loaded::Fault(fault) => (can_restore(fault), true),
            Loaded::Ready(_) => (false, true),
            Loaded::Waiting => (false, false),
        };
        if self.route.view() == View::Restore || is_lost {
            self.restore_form(window, cx);
        } else if let Some(form) = &self.forms.restore
            && is_known
            && !form.read(cx).is_running()
        {
            self.forms.restore = None;
        }
    }

    /// Makes the page of a study, and keeps it while the person is in a step of the same study, so that the way back shows the same place.
    fn prepare_study(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let here = match self.route.view() {
            View::Study(study) => {
                let page = self.study_page(study, window, cx);
                // The person comes back from the file, which can be another one now.
                if self.forms.file.is_some() {
                    page.update(cx, |page, cx| page.shown(window, cx));
                }
                Some(study)
            }
            View::File(study) | View::Record(study) => Some(study),
            _ => None,
        };
        let known = self.forms.study.as_ref().map(|(study, ..)| *study);
        if known != here {
            self.forms.study = None;
        }
        self.prepare_record(here, window, cx);
        match self.route.view() {
            View::File(study) => {
                self.file_page(study, window, cx);
            }
            _ => (self.forms.file, self.forms.connected) = (None, None),
        }
    }

    /// Makes the record of a study, and keeps it while the person looks at the study itself.
    fn prepare_record(
        &mut self,
        here: Option<ProposalId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let known = self.forms.record.as_ref().map(|(study, ..)| *study);
        if known != here {
            self.forms.record = None;
        }
        if let View::Record(study) = self.route.view()
            && self.forms.record.is_none()
        {
            let desk = self.desk.clone();
            let record = cx.new(|cx| RecordView::new(study, &desk, window, cx));
            let opens = cx.subscribe(&record, |shell, _, Opens(view), cx| shell.open(*view, cx));
            self.forms.record = Some((study, record, opens));
        }
    }

    /// The page of a study.
    pub fn study_page(
        &mut self,
        study: ProposalId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<StudyView> {
        if let Some((_, page, _)) =
            (self.forms.study.as_ref()).filter(|(known, ..)| *known == study)
        {
            return page.clone();
        }
        let desk = self.desk.clone();
        let page = cx.new(|cx| StudyView::new(study, desk, window, cx));
        let changes = [
            cx.subscribe(&page, move |shell, _, Opens(view), cx| {
                // A large file can open after the person went to another place.
                if shell.route.view() == View::Study(study) {
                    shell.open(*view, cx);
                }
            }),
            cx.subscribe_in(&page, window, move |shell, _, _: &Decided, window, cx| {
                // The person can be in another place already.
                if shell.route.view() == View::Study(study) {
                    shell.show_study(study, window, cx);
                }
            }),
        ];
        self.forms.study = Some((study, page.clone(), changes));
        page
    }

    /// Shows a study from its top, after a step of it is done.
    fn show_study(&mut self, study: ProposalId, window: &mut Window, cx: &mut Context<Self>) {
        self.route.finish(View::Study(study));
        window.focus(&self.focus, cx);
        super::moved(cx);
    }

    /// Makes the page of the groups or of the studies when the person opens it, and drops it when the person leaves.
    fn prepare_lists(&mut self, cx: &mut Context<Self>) {
        // While the data is on its way, a page that is there stays.
        let has_groups = |is_there: bool| match self.desk.read(cx).overview() {
            Loaded::Ready(overview) => !overview.groups.is_empty(),
            Loaded::Waiting => is_there,
            Loaded::Fault(_) => false,
        };
        let has_groups = (
            has_groups(self.forms.groups.is_some()),
            has_groups(self.forms.studies.is_some()),
        );
        if self.route.view() != View::Groups || !has_groups.0 {
            (self.forms.groups, self.forms.opens) = (None, None);
        } else if self.forms.groups.is_none() {
            self.groups_page(cx);
        }
        // The list stays while the person looks at one study, so "Show all" is not lost on the way back.
        let has_list = matches!(self.route.view(), View::Studies | View::Study(_));
        if !has_list || !has_groups.1 {
            self.forms.studies = None;
        } else if self.route.view() == View::Studies && self.forms.studies.is_none() {
            let (desk, copies) = (self.desk.clone(), self.copies.clone());
            let page = cx.new(|cx| StudiesPage::new(desk, copies, cx));
            let opens = [
                cx.subscribe(&page, |shell, _, Opens(view), cx| shell.open(*view, cx)),
                cx.subscribe(&page, |shell, _, OpensGroup(group), cx| {
                    shell.open(View::Groups, cx);
                    shell.invite_to(*group, cx);
                }),
            ];
            self.forms.studies = Some((page, opens));
        }
        if self.route.view() != View::History {
            self.forms.history = None;
        } else if self.forms.history.is_none() {
            let desk = self.desk.clone();
            let page = cx.new(|_| HistoryPage::new(desk));
            let opens = cx.subscribe(&page, |shell, _, Opens(view), cx| shell.open(*view, cx));
            self.forms.history = Some((page, opens));
        }
    }

    /// The page of the groups.
    pub fn groups_page(&mut self, cx: &mut Context<Self>) -> Entity<GroupsPage> {
        if let Some(page) = &self.forms.groups {
            return page.clone();
        }
        let (desk, copies) = (self.desk.clone(), self.copies.clone());
        let page = cx.new(|cx| GroupsPage::new(desk, copies, cx));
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
                shell.show_study(study, window, cx);
                let page = shell.study_page(study, window, cx);
                page.update(cx, |page, cx| page.show_what_leaves(window, cx));
            });
        self.forms.connected = Some(connected);
        self.forms.file = Some((study, page.clone()));
        page
    }

    /// The study that the person writes for a group from a template. It stays until the person proposes it.
    pub fn propose_page(
        &mut self,
        group: GroupId,
        template: Template,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ProposePage> {
        if let Some(page) = self.proposal(group, template, cx) {
            return page;
        }
        let page = cx.new(|cx| ProposePage::new(group, template, window, cx));
        let left = cx.subscribe_in(&page, window, move |shell, page, event, window, cx| {
            let here = View::Propose {
                group,
                template: Some(template),
            };
            // The person can be in another place already.
            let is_here = shell.route.view() == here;
            match event {
                Leaves::Proposed(study) => {
                    shell.forms.proposals.retain(|(known, _)| known != page);
                    if is_here {
                        shell.route.finish(View::Study(*study));
                        window.focus(&shell.focus, cx);
                        super::moved(cx);
                    }
                }
                Leaves::Templates => {
                    if is_here {
                        let template = None;
                        shell.open(View::Propose { group, template }, cx);
                        window.focus(&shell.focus, cx);
                    }
                }
            }
            cx.notify();
        });
        self.forms.proposals.push((page.clone(), left));
        page
    }

    /// The study that the person already writes for a group from a template.
    pub(super) fn proposal(
        &self,
        group: GroupId,
        template: Template,
        cx: &App,
    ) -> Option<Entity<ProposePage>> {
        let mut pages = self.forms.proposals.iter().map(|(page, _)| page);
        let page = pages.find(|page| page.read(cx).is_for(group, template));
        page.cloned()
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
                cx.subscribe_in(&form, window, |shell, _, entered: &Entered, window, cx| {
                    (shell.forms.join, shell.forms.entered) = (None, None);
                    shell.entered(*entered, window, cx);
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

    /// Shows what comes after a new group, if the person still waits for it: the studies for a member, and the invitations for an administrator.
    fn entered(&mut self, entered: Entered, window: &mut Window, cx: &mut Context<Self>) {
        let next = match entered {
            Entered::Joined => View::Studies,
            Entered::Created(_) => View::Groups,
        };
        match self.route.view() {
            View::Join | View::Create => self.route.finish(next),
            View::Studies | View::Groups => {
                self.route.open(next);
            }
            _ => return,
        }
        window.focus(&self.focus, cx);
        super::moved(cx);
        if let Entered::Created(group) = entered {
            self.invite_to(group, cx);
        }
    }

    /// Puts the person in the field for the next invitation of a group.
    fn invite_to(&mut self, group: GroupId, cx: &mut Context<Self>) {
        let page = self.groups_page(cx);
        page.update(cx, |page, cx| page.invite_to(group, cx));
    }
}
