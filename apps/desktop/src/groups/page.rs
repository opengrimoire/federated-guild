//! The groups of the organization, with who is in each one.

use gpui::{
    AnyElement, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render,
    Window, div, prelude::*,
};
use guild_app::{GroupId, GroupView, MIN_ORGANIZATIONS, USEFUL_GROUP};
use guild_member::Membership;

use super::Invitations;
use crate::app::route::{Opens, View};
use crate::copies::{Copies, offer};
use crate::format::count;
use crate::parts::button::Button;
use crate::parts::cut::cut;
use crate::parts::facts::fact;
use crate::parts::fold::{Fold, Folds};
use crate::parts::marker::Kind;
use crate::parts::members::members;
use crate::parts::notice::notice;
use crate::parts::page::Page;
use crate::parts::said::said;
use crate::parts::space::{L, S, XL, stack};
use crate::studies::next::can_propose;
use crate::texts::{Language, common, groups, language, propose};
use crate::theme::theme;
use crate::work::Desk;

/// The page of the groups. It is there only while the person is in it, so no invitation opens over another page.
pub struct GroupsPage {
    desk: Entity<Desk>,
    copies: Entity<Copies>,
    /// The group whose organizations are in sight.
    open: Folds<GroupId>,
    /// The invitations of the open group, if this computer administers it.
    invitations: Vec<(GroupId, Entity<Invitations>)>,
    /// The group whose field for a new invitation gets the focus as soon as the group is here.
    invites: Option<GroupId>,
}

impl EventEmitter<Opens> for GroupsPage {}

/// What stands under the name of a group.
fn size(group: &GroupView, language: Language) -> String {
    match group.members.len() {
        0 => groups::nobody(language).to_owned(),
        members => groups::many(language, members),
    }
}

/// What a person has to know about their place in a group before they open it.
fn place(group: &GroupView, language: Language) -> Option<(Kind, gpui::SharedString)> {
    if group.is_administrator {
        Some((Kind::Yours, groups::administers(language).into()))
    } else if group.membership == Membership::Waiting {
        Some((Kind::Waits, groups::waits(language).into()))
    } else {
        None
    }
}

impl GroupsPage {
    /// The page. The only group is open.
    pub fn new(desk: Entity<Desk>, copies: Entity<Copies>, cx: &Context<Self>) -> Self {
        let overview = desk.read(cx).overview().ready();
        let open = overview.and_then(|overview| match &*overview.groups {
            [group] => Some(group.id),
            _ => None,
        });
        Self {
            desk,
            copies,
            open: Folds::new(open),
            invitations: Vec::new(),
            invites: None,
        }
    }

    /// Opens a group.
    pub fn open(&mut self, group: GroupId, cx: &mut Context<Self>) {
        self.open.open(group);
        self.forget_closed();
        cx.notify();
    }

    /// Lets the invitations of the closed groups go. An answer that comes later opens nothing, because its group is not in sight.
    fn forget_closed(&mut self) {
        let open = &self.open;
        self.invitations.retain(|(group, _)| open.is_open(group));
    }

    /// Opens a group and puts the person in the field for its next invitation. A new group can come a moment later than its page.
    pub fn invite_to(&mut self, group: GroupId, cx: &mut Context<Self>) {
        self.invites = Some(group);
        self.open(group, cx);
    }

    /// The invitations of a group. They begin when the page shows the group.
    pub fn invitations(
        &mut self,
        group: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Invitations> {
        let known = self.invitations.iter().find(|(id, _)| *id == group);
        if let Some((_, invitations)) = known {
            return invitations.clone();
        }
        let desk = self.desk.clone();
        let invitations = cx.new(|cx| Invitations::new(group, desk, window, cx));
        self.invitations.push((group, invitations.clone()));
        invitations
    }

    /// The button that goes to another page.
    fn leads(id: &'static str, label: &'static str, view: View, cx: &Context<Self>) -> Button {
        Button::new(id, label).on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(view))))
    }

    /// The way to a new study, and what the size of the group means for it. Only the administrator sees it.
    fn proposal(group: &GroupView, language: Language, cx: &Context<Self>) -> AnyElement {
        if !can_propose(group) {
            let too_few = groups::too_few(language, MIN_ORGANIZATIONS);
            return notice(too_few, None, cx).into_any_element();
        }
        let view = View::Propose {
            group: group.id,
            template: None,
        };
        let button = Self::leads("propose", propose::title(language), view, cx);
        let members = group.members.len();
        let is_small = u32::try_from(members).is_ok_and(|members| members < USEFUL_GROUP);
        if is_small {
            let few = propose::small(language, count(members));
            notice(few, button, cx).into_any_element()
        } else {
            div().flex().child(button).into_any_element()
        }
    }

    /// What an open group shows.
    fn detail(
        &mut self,
        group: &GroupView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let language = language(cx);
        let colors = theme(cx);
        let waiting = (group.membership == Membership::Waiting)
            .then(|| said(groups::waiting(language, &group.name)));
        let proposal = group
            .is_administrator
            .then(|| Self::proposal(group, language, cx));
        let organizations = (!group.members.is_empty()).then(|| {
            let label = groups::organizations(language);
            fact(label, members(&group.members, language), &colors)
        });
        let invitations = group.is_administrator.then(|| {
            let invitations = self.invitations(group.id, window, cx);
            if self.invites == Some(group.id) {
                self.invites = None;
                invitations.update(cx, |invitations, cx| invitations.focus(window, cx));
            }
            invitations
        });
        let address = cut("address", group.server.clone());
        let server = fact(groups::server(language), address, &colors);
        stack(L)
            .children(waiting)
            .children(proposal)
            .children(organizations)
            .children(invitations)
            .child(server)
            .into_any_element()
    }

    /// One group. Two groups can have the same name, so the place in the list makes them different.
    fn group(
        &mut self,
        index: usize,
        group: &GroupView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Fold {
        let language = language(cx);
        let id = group.id;
        let detail = (self.open.is_open(&id)).then(|| self.detail(group, window, cx));
        Fold::new(("group", index), group.name.clone())
            .below(size(group, language))
            .marker(place(group, language))
            .of(&self.open)
            .detail(detail)
            .on_press(cx.listener(move |page, event, _, cx| {
                page.open.press(id, event, cx);
                page.forget_closed();
                cx.notify();
            }))
    }
}

impl Render for GroupsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let overview = self.desk.read(cx).overview().ready();
        let has_studies = overview.is_some_and(|overview| !overview.studies.is_empty());
        let groups = overview.map(|overview| overview.groups.clone());
        let groups = groups.unwrap_or_default();
        let groups: Vec<Fold> = groups
            .iter()
            .enumerate()
            .map(|(index, group)| self.group(index, group, window, cx))
            .collect();
        // With studies, their page has the offer.
        let offer = (!has_studies).then(|| offer(&self.copies, cx)).flatten();
        let content = stack(XL).children(offer).child(stack(S).children(groups));
        let (join, create) = (groups::join_title(language), groups::create_title(language));
        Page::new(content)
            .title(common::groups(language))
            .action(Self::leads("open-join", join, View::Join, cx))
            .action(Self::leads("open-create", create, View::Create, cx))
    }
}
