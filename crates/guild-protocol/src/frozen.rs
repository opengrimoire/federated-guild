use std::collections::BTreeSet;

use guild_compute::{ComputeError, Selection};
use guild_secagg::{Basis, Identity, Keys, Session};

use crate::sum::{counts_terms, values_terms};
use crate::{Approval, Attempt, Charter, MemberList, Proposal, Roster, Sum, SumId, Verified};

/// Why some documents do not form one frozen group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GroupError {
    /// A document names another group, list or proposal.
    #[error("the documents of the study do not belong together")]
    Mixed,
    /// The roster has somebody who is not in the member list of the proposal.
    #[error("the roster has somebody who is not in the group")]
    Stranger,
    /// The approvals are not exactly the ones of the roster.
    #[error("the approvals are not the ones that the administrator signed")]
    Approvals,
    /// Fewer organizations than the study requires.
    #[error("too few organizations approved")]
    TooSmall,
    /// The study does not fit in a sum.
    #[error(transparent)]
    Compute(#[from] ComputeError),
    /// The secure sum refuses the group.
    #[error(transparent)]
    Sum(#[from] guild_secagg::Error),
}

/// The exact organizations and keys of a study that started. Every session of the study comes from here, on the server and on each member.
#[derive(Clone, Debug)]
pub struct FrozenGroup {
    proposal: Verified<Proposal>,
    identities: BTreeSet<Identity>,
    approvals: Vec<Verified<Approval>>,
}

impl FrozenGroup {
    /// Checks that all documents belong together.
    ///
    /// # Errors
    ///
    /// Returns the first reason why they do not.
    pub fn new(
        charter: &Verified<Charter>,
        list: &Verified<MemberList>,
        proposal: Verified<Proposal>,
        roster: &Verified<Roster>,
        mut approvals: Vec<Verified<Approval>>,
    ) -> Result<Self, GroupError> {
        let together = list.group == charter.id()
            && proposal.group == charter.id()
            && proposal.members == list.id()
            && roster.proposal == proposal.id();
        if !together {
            return Err(GroupError::Mixed);
        }
        if roster
            .entries
            .iter()
            .any(|entry| list.member(&entry.member).is_none())
        {
            return Err(GroupError::Stranger);
        }
        if usize::try_from(proposal.study.rules.min_group)
            .is_ok_and(|minimum| roster.entries.len() < minimum)
        {
            return Err(GroupError::TooSmall);
        }
        approvals.sort_by_key(|approval| approval.member);
        let expected = roster
            .entries
            .iter()
            .map(|entry| (entry.member, entry.approval));
        let found = approvals
            .iter()
            .map(|approval| (approval.member, approval.id()));
        if !expected.eq(found)
            || approvals
                .iter()
                .any(|approval| approval.proposal != proposal.id())
        {
            return Err(GroupError::Approvals);
        }
        Ok(Self {
            proposal,
            identities: roster.identities(),
            approvals,
        })
    }

    /// The proposal.
    pub fn proposal(&self) -> &Verified<Proposal> {
        &self.proposal
    }

    /// The organizations, in the order of the positions of a session.
    pub fn identities(&self) -> &BTreeSet<Identity> {
        &self.identities
    }

    fn keys(&self, sum: SumId) -> Result<Vec<Keys>, GroupError> {
        self.approvals
            .iter()
            .map(|approval| approval.keys.get(sum.index()).cloned())
            .collect::<Option<_>>()
            .ok_or(GroupError::Approvals)
    }

    /// The session of the sum of the counts.
    ///
    /// # Errors
    ///
    /// Fails when the secure sum refuses the group.
    pub fn counts_session(&self, attempt: Attempt) -> Result<Session, GroupError> {
        let terms = counts_terms(&self.proposal.id(), &self.proposal.study, attempt)?;
        let keys = self.keys(SumId::new(Sum::Counts, attempt))?;
        Ok(Session::new(terms, &self.identities, keys)?)
    }

    /// The session of the sum of the values, which continues with the contributors of the counts.
    ///
    /// # Errors
    ///
    /// Fails when the selection does not belong to the study, or the secure sum refuses the group.
    pub fn values_session(
        &self,
        attempt: Attempt,
        basis: Basis,
        selection: &Selection,
    ) -> Result<Session, GroupError> {
        let terms = values_terms(
            &self.proposal.id(),
            &self.proposal.study,
            attempt,
            basis,
            selection,
        )?;
        let keys = self.keys(SumId::new(Sum::Values, attempt))?;
        Ok(Session::new(terms, &self.identities, keys)?)
    }
}
