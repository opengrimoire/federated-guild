//! The studies that the example proposes. The checks are the ones of the app, with the calendar of today.

use guild_app::examples::{check_draft, start_draft};
use guild_app::{
    DraftCheck, Fault, GroupId, ProposalId, Situation, StudyDraft, StudyLine, Template,
};
use jiff::civil::Date;
use jiff::{Timestamp, tz::TimeZone};

use super::groups::proposed;

/// The day of the server, as in the app.
fn today() -> Date {
    TimeZone::UTC.to_datetime(Timestamp::now()).date()
}

impl super::Example {
    /// Organizations of a group that the example administers.
    fn administered(&self, id: &GroupId) -> Result<u32, Fault> {
        let overview = self.overview.borrow();
        let group = overview.groups.iter().find(|group| group.id == *id);
        let group = group.ok_or(Fault::Unknown)?;
        if !group.is_administrator {
            return Err(Fault::NotAdministrator);
        }
        Ok(u32::try_from(group.members.len()).unwrap_or(u32::MAX))
    }

    #[expect(clippy::unused_async, reason = "the real core reads its database")]
    pub async fn start_draft(
        &self,
        group: &GroupId,
        template: Template,
    ) -> Result<StudyDraft, Fault> {
        let members = self.administered(group)?;
        Ok(start_draft(template, members, today()))
    }

    #[expect(clippy::unused_async, reason = "the real core reads its database")]
    pub async fn check_draft(
        &self,
        group: &GroupId,
        draft: &StudyDraft,
    ) -> Result<DraftCheck, Fault> {
        let members = self.administered(group)?;
        Ok(check_draft(draft, members, today()))
    }

    /// Adds the study to the list, open for the decisions of the others.
    pub async fn propose(&self, group: &GroupId, draft: &StudyDraft) -> Result<ProposalId, Fault> {
        let check = self.check_draft(group, draft).await?;
        if !check.problems.is_empty() {
            return Err(Fault::UnfitStudy);
        }
        self.refused()?;
        let mut id = None;
        self.overview.send_modify(|overview| {
            let number = overview.studies.len();
            let line = StudyLine {
                group: *group,
                title: draft.title.trim().to_owned(),
                first_period: draft.first_period,
                last_period: draft.last_period,
                situation: Situation::Open,
                invited: check.members,
                required: draft.min_group,
                approvals: Some(1),
                can_withdraw: true,
                ..proposed(number, draft.decision_days)
            };
            id = Some(line.id);
            overview.studies.insert(0, line);
        });
        id.ok_or(Fault::Unknown)
    }
}
