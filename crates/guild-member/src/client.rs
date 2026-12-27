//! The requests of a member or an administrator to one server.
//!
//! Nothing here trusts an answer. The runtime checks each document with the keys that it knows.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use guild_protocol::{
    Approval, Challenge, Charter, Document, Documents, GroupId, GroupStatus, InvitationId,
    JoinRequest, ListId, Login, MemberList, Message, NewGroup, Problem, Proposal, ProposalId,
    Roster, ServerError, SumId, Token, limits,
};
use guild_secagg::{Identity, MAX_LENGTH, SigningKey};
use serde::Serialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::transport::{Method, Request, Response, Transport};
use crate::{Error, Result};

/// The most bytes of a short answer.
const SMALL: usize = 4 * 1024;
/// The most bytes of the state of a group.
const STATUS: usize = 1024 * 1024;
/// The most bytes of one message or opening of a sum.
const MESSAGE: usize = size_of::<u128>() * MAX_LENGTH + 1024 * 1024;
/// The most answers to invitations at one time.
const REQUESTS: usize = 1000;
/// How often a request waits when the server is busy.
const WAITS: usize = 10;
const WAIT: Duration = Duration::from_secs(1);

/// The logins that are still valid. They live only in memory.
#[derive(Default)]
pub(crate) struct Tokens(Mutex<HashMap<(GroupId, Identity), String>>);

impl Tokens {
    fn get(&self, key: &(GroupId, Identity)) -> Option<String> {
        let tokens = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tokens.get(key).cloned()
    }

    fn set(&self, key: (GroupId, Identity), token: Option<String>) {
        let mut tokens = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match token {
            Some(token) => tokens.insert(key, token),
            None => tokens.remove(&key),
        };
    }
}

/// One group on one server, with the key that signs the login.
pub(crate) struct Client<'a, T> {
    pub transport: &'a T,
    pub tokens: &'a Tokens,
    pub server: &'a Url,
    pub group: GroupId,
    pub key: &'a SigningKey,
}

fn documents(number: usize, each: usize) -> usize {
    // Hexadecimal text with quotes and a comma.
    number * (2 * each + 3) + SMALL
}

fn read<T: DeserializeOwned>(body: &[u8]) -> Result<T> {
    serde_json::from_slice(body).map_err(|_| Error::Contradiction("an answer cannot be read"))
}

fn write(content: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(content).map_err(|_| Error::Broken("a request cannot be written"))
}

fn check(response: Response) -> Result<Vec<u8>> {
    if (200..300).contains(&response.status) {
        return Ok(response.body);
    }
    let problem: Result<Problem, _> = serde_json::from_slice(&response.body);
    // A proxy in front of the server answers in its own way.
    Err(problem
        .map_or(ServerError::Internal, |problem| problem.error)
        .into())
}

impl<T: Transport> Client<'_, T> {
    async fn send(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Vec<u8>,
        limit: usize,
    ) -> Result<Vec<u8>> {
        let url = self
            .server
            .join(&format!("v1/{path}"))
            .map_err(|_| Error::Broken("the address of the server is not valid"))?;
        let request = Request {
            method,
            url,
            token: token.map(str::to_owned),
            body,
            limit: limit.max(SMALL),
        };
        let mut waits = 0;
        loop {
            let answer = check(self.transport.send(request.clone()).await?);
            match answer {
                Err(Error::Server(ServerError::TooManyRequests)) if waits < WAITS => {
                    waits += 1;
                    tokio::time::sleep(WAIT).await;
                }
                answer => return answer,
            }
        }
    }

    async fn login(&self) -> Result<String> {
        let path = |name| format!("groups/{}/{name}", self.group);
        let nonce = self
            .send(Method::Post, &path("challenge"), None, Vec::new(), SMALL)
            .await?;
        let challenge: Challenge = read(&nonce)?;
        let login = Login::new(self.key, self.server, &self.group, challenge.nonce);
        let token = self
            .send(Method::Post, &path("login"), None, write(&login)?, SMALL)
            .await?;
        let token: Token = read(&token)?;
        let is_simple = |text: &str| text.bytes().all(|byte| byte.is_ascii_alphanumeric());
        if token.token.is_empty() || !is_simple(&token.token) {
            return Err(Error::Contradiction("a login has a wrong form"));
        }
        Ok(token.token)
    }

    /// Sends a request with a login. A login can end at any time, so it tries once more with a new one.
    async fn ask(
        &self,
        method: Method,
        path: &str,
        body: Vec<u8>,
        limit: usize,
    ) -> Result<Vec<u8>> {
        let key = (self.group, Identity::from(self.key));
        let path = format!("groups/{}/{path}", self.group);
        if let Some(token) = self.tokens.get(&key) {
            match self
                .send(method, &path, Some(&token), body.clone(), limit)
                .await
            {
                Err(Error::Server(ServerError::Login)) => self.tokens.set(key, None),
                answer => return answer,
            }
        }
        let token = self.login().await?;
        self.tokens.set(key, Some(token.clone()));
        self.send(method, &path, Some(&token), body, limit).await
    }

    async fn get(&self, path: &str, limit: usize) -> Result<Vec<u8>> {
        self.ask(Method::Get, path, Vec::new(), limit).await
    }

    async fn post(&self, path: &str, body: &[u8]) -> Result<()> {
        self.ask(Method::Post, path, body.to_vec(), SMALL).await?;
        Ok(())
    }

    // Without a login.

    pub async fn create(&self, charter: &[u8], code: Option<String>) -> Result<()> {
        let new = NewGroup {
            code,
            charter: charter.to_vec(),
        };
        self.send(Method::Post, "groups", None, write(&new)?, SMALL)
            .await?;
        Ok(())
    }

    pub async fn charter(&self) -> Result<Vec<u8>> {
        let path = format!("groups/{}/charter", self.group);
        self.send(Method::Get, &path, None, Vec::new(), Charter::LIMIT)
            .await
    }

    pub async fn join(&self, request: &[u8]) -> Result<()> {
        let path = format!("groups/{}/join", self.group);
        self.send(Method::Post, &path, None, request.to_vec(), SMALL)
            .await?;
        Ok(())
    }

    // The group.

    pub async fn status(&self) -> Result<GroupStatus> {
        read(&self.get("status", STATUS).await?)
    }

    pub async fn list(&self, list: &ListId) -> Result<Vec<u8>> {
        self.get(&format!("lists/{list}"), MemberList::LIMIT).await
    }

    pub async fn add_list(&self, list: &[u8]) -> Result<()> {
        self.post("lists", list).await
    }

    pub async fn requests(&self) -> Result<Vec<Vec<u8>>> {
        let limit = documents(REQUESTS, JoinRequest::LIMIT);
        let requests: Documents = read(&self.get("requests", limit).await?)?;
        Ok(requests.documents)
    }

    pub async fn invite(&self, invitation: &InvitationId) -> Result<()> {
        self.post(&format!("invitations/{invitation}"), &[]).await
    }

    pub async fn remove_invitation(&self, invitation: &InvitationId) -> Result<()> {
        let path = format!("invitations/{invitation}");
        self.ask(Method::Delete, &path, Vec::new(), SMALL).await?;
        Ok(())
    }

    // Studies.

    pub async fn propose(&self, proposal: &[u8]) -> Result<()> {
        self.post("studies", proposal).await
    }

    pub async fn proposal(&self, study: &ProposalId) -> Result<Vec<u8>> {
        self.get(&format!("studies/{study}"), Proposal::LIMIT).await
    }

    pub async fn withdraw(&self, study: &ProposalId) -> Result<()> {
        let path = format!("studies/{study}");
        self.ask(Method::Delete, &path, Vec::new(), SMALL).await?;
        Ok(())
    }

    pub async fn approvals(&self, study: &ProposalId) -> Result<Vec<Vec<u8>>> {
        let limit = documents(limits::MEMBERS, Approval::LIMIT);
        let path = format!("studies/{study}/approvals");
        let approvals: Documents = read(&self.get(&path, limit).await?)?;
        Ok(approvals.documents)
    }

    pub async fn approve(&self, study: &ProposalId, approval: &[u8]) -> Result<()> {
        self.post(&format!("studies/{study}/approvals"), approval)
            .await
    }

    pub async fn roster(&self, study: &ProposalId) -> Result<Vec<u8>> {
        self.get(&format!("studies/{study}/roster"), Roster::LIMIT)
            .await
    }

    pub async fn start(&self, study: &ProposalId, roster: &[u8]) -> Result<()> {
        self.post(&format!("studies/{study}/roster"), roster).await
    }

    pub async fn finished(&self, study: &ProposalId) -> Result<()> {
        self.post(&format!("studies/{study}/finished"), &[]).await
    }

    // Sums.

    pub async fn give(
        &self,
        study: &ProposalId,
        sum: SumId,
        kind: Message,
        body: &[u8],
    ) -> Result<()> {
        let path = format!("studies/{study}/{sum}/{}", kind.name());
        self.post(&path, body).await
    }

    pub async fn take(&self, study: &ProposalId, sum: SumId, name: &str) -> Result<Vec<u8>> {
        self.get(&format!("studies/{study}/{sum}/{name}"), MESSAGE)
            .await
    }

    pub async fn contribution(
        &self,
        study: &ProposalId,
        sum: SumId,
        position: usize,
    ) -> Result<Vec<u8>> {
        self.take(study, sum, &format!("contributions/{position}"))
            .await
    }
}
