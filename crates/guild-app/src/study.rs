//! One study: what a person needs to decide, to wait and to look back.

use guild_member::{SentSum, StudyResult, system_clock};
use guild_protocol::ProposalId;
use guild_study::{Analysis, Statistic, Study};
use serde::Serialize;

use crate::numbers::{NumbersPage, ResultPage};
use crate::{App, Fault, Result, StudyLine};

/// What the others can still find out when an organization takes part. The interface has a sentence for each one, and `docs/privacy.md` has the test of each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Exposure {
    /// All the others together can subtract their numbers from the total.
    OthersTogether,
    /// The group and the server see who takes part.
    Participation,
    /// The group sees how many organizations have data in each category and period.
    Counts,
    /// The group sees the total number of rows.
    Rows,
    /// A very large organization is most of a total of rows.
    LargeMember,
    /// The averages of a few organizations and their spread leave few possible values for each one.
    FewAverages,
    /// One organization that lies about where it has data opens a part with too few organizations.
    FalseCount,
    /// An administrator can invite organizations that do not exist.
    MemberList,
    /// Organizations that help the server lower the protection.
    Helpers,
}

/// Everything about one study, except its numbers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StudyPage {
    /// The same as in the list of studies.
    pub line: StudyLine,
    /// The name of its group.
    pub group_name: String,
    /// The server.
    pub server: String,
    /// The study.
    pub content: Study,
    /// Exactly the text that the approval signs.
    pub definition: String,
    /// The names of the organizations that the administrator asked.
    pub asked: Option<Vec<String>>,
    /// The names of the ones that take part, after the start.
    pub participants: Option<Vec<String>>,
    /// When this organization approved, in seconds since 1970.
    pub approved: Option<i64>,
    /// What the others can still find out.
    pub exposures: Vec<Exposure>,
    /// Which sums left this computer.
    pub sent: Vec<SentSum>,
}

pub(crate) fn exposures(study: &Study) -> Vec<Exposure> {
    use Exposure::{
        Counts, FalseCount, FewAverages, Helpers, LargeMember, MemberList, OthersTogether,
        Participation, Rows,
    };
    let has = |statistic: Statistic| match &study.analysis {
        Analysis::Benchmark { measures } => measures
            .iter()
            .any(|measure| measure.statistics.contains(&statistic)),
        Analysis::Regression(_) => statistic == Statistic::Rows,
    };
    let mut found = vec![OthersTogether, MemberList, Counts, FalseCount, Rows];
    if has(Statistic::Rows) {
        found.push(LargeMember);
    }
    if has(Statistic::Organizations) {
        found.push(FewAverages);
    }
    found.extend([Participation, Helpers]);
    found
}

impl App {
    /// One study with everything that a person needs to decide.
    ///
    /// # Errors
    ///
    /// Fails when this installation does not know the study.
    pub async fn study(&self, id: &ProposalId) -> Result<StudyPage> {
        let desk = self.desk().await?;
        let studies = desk.runtime.studies().await?;
        let study = studies.into_iter().find(|study| study.id == *id);
        let study = study.ok_or(Fault::Unknown)?;
        let groups = desk.runtime.groups().await?;
        let group = groups.into_iter().find(|group| group.id == study.group);
        let group = group.ok_or(Fault::Unknown)?;
        // The numbers of a model have no words yet, but the rest of the study has.
        let sent = match desk.runtime.disclosure(id).await.map_err(Fault::from) {
            Err(Fault::UnknownAnalysis) => None,
            sent => sent?,
        };
        let bytes = study.content.canonical_bytes();
        Ok(StudyPage {
            line: StudyLine::new(&study, system_clock()(), None),
            group_name: group.name,
            server: group.server,
            definition: String::from_utf8_lossy(&bytes).into_owned(),
            exposures: exposures(&study.content),
            content: study.content,
            asked: study.asked,
            participants: study.participants,
            approved: study.approved,
            sent: sent.map(|sent| sent.sums).unwrap_or_default(),
        })
    }

    /// The numbers that left this computer for a study, before their protection.
    ///
    /// # Errors
    ///
    /// Fails when nothing left.
    pub async fn sent_numbers(&self, id: &ProposalId, page: usize) -> Result<NumbersPage> {
        let sent = self.desk().await?.runtime.disclosure(id).await?;
        let sent = sent.ok_or(Fault::Unknown)?;
        Ok(NumbersPage::new(&sent.study, &sent.cells, page))
    }

    /// The result of a study next to the own numbers.
    ///
    /// # Errors
    ///
    /// Fails when there is no result.
    pub async fn result(&self, id: &ProposalId, page: usize) -> Result<ResultPage> {
        let (study, result) = self.found_result(id).await?;
        Ok(ResultPage::new(&study, &result, page))
    }

    pub(crate) async fn found_result(&self, id: &ProposalId) -> Result<(Study, StudyResult)> {
        let desk = self.desk().await?;
        let studies = desk.runtime.studies().await?;
        let study = studies.into_iter().find(|study| study.id == *id);
        let study = study.ok_or(Fault::Unknown)?;
        let result = desk.runtime.result(id).await?;
        Ok((study.content, result.ok_or(Fault::Unknown)?))
    }

    /// Says no to a study. The person can still change it until the end of the time to decide.
    ///
    /// # Errors
    ///
    /// Fails when it is too late.
    pub async fn decline(&self, id: &ProposalId) -> Result<()> {
        let desk = self.desk().await?;
        let done = desk.runtime.decline(id).await;
        if done.is_ok() {
            let mut place = self.file.lock().await;
            place.take_if(|draft| draft.is_for(id));
        }
        desk.changed().await;
        Ok(done?)
    }

    /// Stops the help of this organization. It cannot be taken back.
    ///
    /// # Errors
    ///
    /// Fails when the study already ended.
    pub async fn stop(&self, id: &ProposalId) -> Result<()> {
        let desk = self.desk().await?;
        let done = desk.runtime.stop(id).await;
        desk.changed().await;
        Ok(done?)
    }

    /// Starts a study before the end of the time to decide. Only the administrator can do it.
    ///
    /// # Errors
    ///
    /// Fails when too few organizations approved, or when the group could show a few of them.
    pub async fn start(&self, id: &ProposalId) -> Result<()> {
        let desk = self.desk().await?;
        let done = desk.runtime.start(id).await;
        desk.changed().await;
        Ok(done?)
    }

    /// Takes a study back before its start. Only the administrator can do it.
    ///
    /// # Errors
    ///
    /// Fails when it already started.
    pub async fn withdraw(&self, id: &ProposalId) -> Result<()> {
        let desk = self.desk().await?;
        let done = desk.runtime.withdraw(id).await;
        desk.changed().await;
        Ok(done?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;

    #[test]
    fn a_large_member_is_only_exposed_by_an_average_of_all_rows() {
        let mut study = samples::study();
        assert!(exposures(&study).contains(&Exposure::LargeMember));
        if let Analysis::Benchmark { measures } = &mut study.analysis {
            measures[0].statistics = vec![Statistic::Organizations];
        }
        let found = exposures(&study);
        assert!(!found.contains(&Exposure::LargeMember));
        assert_eq!(found.len(), 8);
    }

    #[test]
    fn the_averages_of_a_few_are_only_exposed_by_an_average_of_organizations() {
        let mut study = samples::study();
        if let Analysis::Benchmark { measures } = &mut study.analysis {
            measures[0].statistics = vec![Statistic::Organizations];
        }
        assert!(exposures(&study).contains(&Exposure::FewAverages));
        if let Analysis::Benchmark { measures } = &mut study.analysis {
            measures[0].statistics = vec![Statistic::Rows];
        }
        assert!(!exposures(&study).contains(&Exposure::FewAverages));
    }

    #[test]
    fn every_study_says_that_one_organization_can_lie_about_its_data() {
        let mut study = samples::study();
        assert!(exposures(&study).contains(&Exposure::FalseCount));
        if let Analysis::Benchmark { measures } = &mut study.analysis {
            measures[0].statistics = vec![Statistic::Organizations];
        }
        assert!(exposures(&study).contains(&Exposure::FalseCount));
    }

    #[test]
    fn the_privacy_document_has_every_fact_that_the_approval_page_says() {
        let document = include_str!("../../../docs/privacy.md");
        for exposure in exposures(&samples::study()) {
            let name = serde_json::to_value(exposure).unwrap();
            let cell = format!("| `{}` |", name.as_str().unwrap());
            assert!(document.contains(&cell), "{cell}");
        }
    }
}
