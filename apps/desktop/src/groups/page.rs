//! The groups of the organization, with who is in each one.

use gpui::{
    AnyElement, AppContext, Context, Div, Entity, EventEmitter, IntoElement, ParentElement, Render,
    Styled, Window, div, prelude::*,
};
use guild_app::{GroupId, GroupView, USEFUL_GROUP};
use guild_member::Membership;

use super::Invitations;
use crate::app::route::{Opens, View};
use crate::copies::{Copies, offer};
use crate::parts::button::Button;
use crate::parts::cut::cut;
use crate::parts::facts::fact;
use crate::parts::heading::{section, title};
use crate::parts::members::members;
use crate::parts::said::said;
use crate::parts::space::{M, S, XL, XXL};
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::{Language, common, groups, language, propose};
use crate::theme::{theme, u};
use crate::work::Desk;

/// The page of the groups. It is there only while the person is in it, so no invitation opens over another page.
pub struct GroupsPage {
    desk: Entity<Desk>,
    copies: Entity<Copies>,
    /// The invitations of each group that this computer administers.
    invitations: Vec<(GroupId, Entity<Invitations>)>,
    /// The group whose field for a new invitation gets the focus as soon as the group is here.
    invites: Option<GroupId>,
}

impl EventEmitter<Opens> for GroupsPage {}

impl GroupsPage {
    pub fn new(desk: Entity<Desk>, copies: Entity<Copies>) -> Self {
        Self {
            desk,
            copies,
            invitations: Vec::new(),
            invites: None,
        }
    }

    /// Puts the person in the field for the next invitation of a group. A new group can come a moment later than its page.
    pub fn invite_to(&mut self, group: GroupId, cx: &mut Context<Self>) {
        self.invites = Some(group);
        cx.notify();
    }

    /// The invitations of a group. They begin when the page shows the group for the first time.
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

    /// What only the administrator sees: the way to a new study, and what a small group means for it.
    fn administration(group: &GroupView, language: Language, cx: &Context<Self>) -> Div {
        let propose = View::Propose {
            group: group.id,
            template: None,
        };
        let members = group.members.len();
        // A group without anybody has no result at all, so nothing in it can stay hidden.
        let small = u32::try_from(members)
            .ok()
            .filter(|members| (1..USEFUL_GROUP).contains(members))
            .map(|_| propose::small(language, members));
        div()
            .flex()
            .flex_col()
            .gap(S)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_x(XL)
                    .gap_y(S)
                    .child(said(groups::administers(language)))
                    .child(
                        Self::leads("propose", propose::title(language), propose, cx)
                            .disabled(members == 0),
                    ),
            )
            .children(small.map(|text| {
                div()
                    .max_w(u(PROSE))
                    .note()
                    .text_color(theme(cx).text_2)
                    .child(said(text.in_sight()))
            }))
    }

    /// One group. Two groups can have the same name, so the place in the list makes them different.
    fn group(
        &mut self,
        index: usize,
        group: &GroupView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let language = language(cx);
        let colors = theme(cx);
        let waiting = (group.membership == Membership::Waiting).then(|| {
            div()
                .max_w(u(PROSE))
                .child(said(groups::waiting(language, &group.name)))
        });
        let administration = group
            .is_administrator
            .then(|| Self::administration(group, language, cx));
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
            fact(groups::invitations(language), invitations, &colors)
        });
        let server = fact(
            groups::server(language),
            cut("address", group.server.clone()),
            &colors,
        );
        div()
            .id(("group", index))
            .child(section(group.name.clone(), cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(M)
                    .children(waiting)
                    .children(administration)
                    .children(organizations)
                    .children(invitations)
                    .child(server),
            )
            .into_any_element()
    }
}

impl Render for GroupsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let overview = self.desk.read(cx).overview().ready();
        let has_studies = overview.is_some_and(|overview| !overview.studies.is_empty());
        let groups = overview.map(|overview| overview.groups.clone());
        let groups = groups.unwrap_or_default();
        let groups: Vec<AnyElement> = groups
            .iter()
            .enumerate()
            .map(|(index, group)| self.group(index, group, window, cx))
            .collect();
        let actions = div()
            .flex()
            .flex_wrap()
            .gap(S)
            .child(Self::leads(
                "open-join",
                groups::join_title(language),
                View::Join,
                cx,
            ))
            .child(Self::leads(
                "open-create",
                groups::create_title(language),
                View::Create,
                cx,
            ));
        div()
            .body()
            .flex()
            .flex_col()
            .gap(XXL)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_x(XL)
                    .gap_y(S)
                    .child(title(common::groups(language)))
                    .child(actions),
            )
            // With studies, their page has the offer.
            .children((!has_studies).then(|| offer(&self.copies, cx)).flatten())
            .children(groups)
    }
}
