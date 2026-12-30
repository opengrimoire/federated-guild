//! The one next thing when the list of studies is empty.

use guild_app::{GroupView, MIN_ORGANIZATIONS};
use guild_member::Membership;

/// What a person reads in the place of the list, and what they can do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next<'a> {
    /// The person administers this group and it has enough organizations, so a study can begin here.
    Propose(&'a GroupView),
    /// The person administers this group and it has too few organizations for a study.
    Invite(&'a GroupView),
    /// No group has let the organization in yet, and this is the first one.
    Wait(&'a GroupView),
    /// The administrator of this group has to propose a study.
    Nothing(&'a GroupView),
}

/// Whether the person can propose a study to a group. A study needs at least this many organizations.
pub fn can_propose(group: &GroupView) -> bool {
    let members = u32::try_from(group.members.len()).unwrap_or(u32::MAX);
    group.is_administrator && members >= MIN_ORGANIZATIONS
}

/// The next thing for a person in these groups, or nothing without a group. What the person can do comes before what others have to do.
pub fn next(groups: &[GroupView]) -> Option<Next<'_>> {
    let first = |is_it: fn(&GroupView) -> bool| groups.iter().find(|group| is_it(group));
    if let Some(group) = first(can_propose) {
        Some(Next::Propose(group))
    } else if let Some(group) = first(|group| group.is_administrator) {
        Some(Next::Invite(group))
    } else if let Some(group) = first(|group| group.membership != Membership::Waiting) {
        Some(Next::Nothing(group))
    } else {
        groups.first().map(Next::Wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A group where this many organizations are.
    fn group(name: &str, members: u32) -> GroupView {
        GroupView {
            id: [1; 32].into(),
            name: name.to_owned(),
            server: "https://comercios.example/".to_owned(),
            is_administrator: false,
            membership: Membership::Member,
            members: (0..members).map(|number| number.to_string()).collect(),
            invited: Vec::new(),
            answered: None,
            fault: None,
        }
    }

    fn own(name: &str, members: u32) -> GroupView {
        GroupView {
            is_administrator: true,
            membership: Membership::Outside,
            ..group(name, members)
        }
    }

    fn waiting() -> GroupView {
        GroupView {
            membership: Membership::Waiting,
            ..group("Hotels", 0)
        }
    }

    #[test]
    fn a_member_waits_for_the_administrator() {
        let groups = [waiting(), group("Shops", 30)];
        assert_eq!(next(&groups), Some(Next::Nothing(&groups[1])));
    }

    #[test]
    fn an_organization_that_nobody_let_in_waits() {
        let groups = [waiting(), waiting()];
        assert_eq!(next(&groups), Some(Next::Wait(&groups[0])));
    }

    #[test]
    fn an_administrator_with_too_few_organizations_invites_more() {
        for members in [0, MIN_ORGANIZATIONS - 1] {
            let groups = [group("Shops", 30), own("Offices", members)];
            assert_eq!(next(&groups), Some(Next::Invite(&groups[1])));
        }
    }

    #[test]
    fn an_administrator_with_enough_organizations_proposes() {
        let groups = [own("New", 1), own("Offices", MIN_ORGANIZATIONS)];
        assert_eq!(next(&groups), Some(Next::Propose(&groups[1])));
    }

    /// The mistake: a member finds a button that only the administrator can use.
    #[test]
    fn only_an_administrator_can_propose() {
        assert!(!can_propose(&group("Shops", 30)));
        assert!(!can_propose(&own("Offices", MIN_ORGANIZATIONS - 1)));
        assert!(can_propose(&own("Offices", MIN_ORGANIZATIONS)));
    }
}
