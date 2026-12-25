//! The addresses of the server. Each function reads a request, asks the service and writes the answer.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{ConnectInfo, Path, State};
use axum::http::header::{
    AUTHORIZATION, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE, WWW_AUTHENTICATE,
};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use guild_protocol::{
    Approval, Challenge, Charter, Document, Documents, GroupId, InvitationId, JoinRequest, ListId,
    Login, MemberList, Message, NewGroup, Problem, Proposal, ProposalId, Roster, ServerError,
    SumId, Token, hex,
};
use guild_secagg::Identity;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

use crate::config::Config;
use crate::limits::{KEYS, REQUEST, RateLimiter, Source};
use crate::listener::Peer;
use crate::logins::Caller;
use crate::{Error, Service, report};

/// The largest request that is not a document or a message.
const SMALL: usize = 4 * 1024;
/// How long a large message waits for memory.
const PATIENCE: Duration = Duration::from_secs(30);
const KILOBYTE: usize = 1024;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// What all requests share.
struct App {
    service: Arc<Service>,
    strangers: RateLimiter<Source>,
    members: RateLimiter<(GroupId, Identity)>,
    creations: RateLimiter<Source>,
    /// Kilobytes of messages in memory.
    transit: Arc<Semaphore>,
    transit_size: usize,
    behind_proxy: bool,
}

type Shared = State<Arc<App>>;
type Answer = Result<Response, Refused>;

/// An error on its way to the client.
struct Refused(Error);

impl<E: Into<Error>> From<E> for Refused {
    fn from(error: E) -> Self {
        Self(error.into())
    }
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        let error = self.0.answer();
        let status = match error {
            ServerError::Login => StatusCode::UNAUTHORIZED,
            ServerError::Forbidden => StatusCode::FORBIDDEN,
            ServerError::NotFound => StatusCode::NOT_FOUND,
            ServerError::Conflict | ServerError::NotNow => StatusCode::CONFLICT,
            ServerError::Invalid => StatusCode::UNPROCESSABLE_ENTITY,
            ServerError::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            ServerError::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            ServerError::Full => StatusCode::INSUFFICIENT_STORAGE,
            ServerError::Internal => {
                report(&self.0);
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        let mut response = json(&Problem { error });
        *response.status_mut() = status;
        if error == ServerError::Login
            && let Ok(scheme) = "Bearer".parse()
        {
            response.headers_mut().insert(WWW_AUTHENTICATE, scheme);
        }
        response
    }
}

fn json(value: &impl Serialize) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => (
            [
                (CONTENT_TYPE, "application/json"),
                (CACHE_CONTROL, "no-store"),
            ],
            body,
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn bytes(body: impl Into<Body>) -> Response {
    (
        [
            (CONTENT_TYPE, "application/octet-stream"),
            (CACHE_CONTROL, "no-store"),
        ],
        body.into(),
    )
        .into_response()
}

fn done() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

/// Bytes that keep their part of the memory limit until they are sent.
struct Reserved {
    bytes: Vec<u8>,
    _permit: OwnedSemaphorePermit,
}

impl AsRef<[u8]> for Reserved {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

impl App {
    /// Where a request comes from.
    fn source(&self, peer: Peer, headers: &HeaderMap) -> Source {
        // The proxy adds the address that it sees at the end, and the client can write the ones before it.
        let forwarded = || {
            let last = headers.get_all("x-forwarded-for").iter().next_back()?;
            let last = last.to_str().ok()?.rsplit(',').next()?;
            last.trim().parse::<IpAddr>().ok()
        };
        self.behind_proxy
            .then(forwarded)
            .flatten()
            .unwrap_or(peer.0.ip())
            .into()
    }

    /// Counts a request of somebody without a login.
    fn stranger(&self, peer: Peer, headers: &HeaderMap) -> Result<(), ServerError> {
        let source = self.source(peer, headers);
        if self.strangers.allow(source, Instant::now()) {
            Ok(())
        } else {
            Err(ServerError::TooManyRequests)
        }
    }

    /// Finds who sends a request, and counts it.
    fn caller(&self, peer: Peer, headers: &HeaderMap, group: &GroupId) -> Result<Caller, Error> {
        let caller = headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok()?.strip_prefix("Bearer "))
            .ok_or(Error::from(ServerError::Login))
            .and_then(|token| self.service.caller(group, token));
        match caller {
            Ok(caller) => {
                let key = (caller.group, caller.identity);
                if self.members.allow(key, Instant::now()) {
                    Ok(caller)
                } else {
                    Err(ServerError::TooManyRequests.into())
                }
            }
            Err(error) => {
                self.stranger(peer, headers)?;
                Err(error)
            }
        }
    }

    /// Waits until there is memory for a message.
    async fn reserve(&self, size: usize) -> Result<OwnedSemaphorePermit, ServerError> {
        let kilobytes = size.div_ceil(KILOBYTE).min(self.transit_size);
        let kilobytes = u32::try_from(kilobytes).unwrap_or(u32::MAX);
        let permit = Arc::clone(&self.transit).acquire_many_owned(kilobytes);
        match timeout(PATIENCE, permit).await {
            Ok(Ok(permit)) => Ok(permit),
            Ok(Err(_)) => Err(ServerError::Internal),
            Err(_) => Err(ServerError::TooManyRequests),
        }
    }

    /// Reads a body with a limit. The memory stays counted while the caller keeps the permit.
    async fn read(
        &self,
        headers: &HeaderMap,
        body: Body,
        limit: usize,
    ) -> Result<(Bytes, OwnedSemaphorePermit), ServerError> {
        let announced = headers
            .get(CONTENT_LENGTH)
            .and_then(|length| length.to_str().ok()?.parse::<usize>().ok())
            .unwrap_or(limit);
        if announced > limit {
            return Err(ServerError::TooLarge);
        }
        let permit = self.reserve(announced).await?;
        match timeout(REQUEST, to_bytes(body, limit)).await {
            Ok(Ok(bytes)) => Ok((bytes, permit)),
            Ok(Err(_)) => Err(ServerError::TooLarge),
            Err(_) => Err(ServerError::TooManyRequests),
        }
    }

    async fn read_json<T: DeserializeOwned>(
        &self,
        headers: &HeaderMap,
        body: Body,
        limit: usize,
    ) -> Result<T, ServerError> {
        let (body, _permit) = self.read(headers, body, limit).await?;
        serde_json::from_slice(&body).map_err(|_| ServerError::Invalid)
    }
}

/// Makes all addresses of the server.
pub fn router(service: Arc<Service>, config: &Config) -> Router {
    let limits = &config.limits;
    let transit_size = usize::try_from(limits.transit_megabytes.max(1)).unwrap_or(1) * KILOBYTE;
    let per_second = f64::from(limits.requests_per_second.max(1));
    let app = App {
        service,
        strangers: RateLimiter::new(limits.burst, per_second, KEYS),
        members: RateLimiter::new(limits.burst, per_second, KEYS),
        creations: RateLimiter::new(
            limits.groups_per_address,
            f64::from(limits.groups_per_address) / DAY.as_secs_f64(),
            KEYS,
        ),
        transit: Arc::new(Semaphore::new(transit_size)),
        transit_size,
        behind_proxy: config.behind_proxy,
    };
    let group = Router::new()
        .route("/charter", get(charter))
        .route("/join", post(join))
        .route("/challenge", post(challenge))
        .route("/login", post(login))
        .route("/status", get(status))
        .route("/lists", post(add_list))
        .route("/lists/{list}", get(list))
        .route("/requests", get(requests))
        .route("/invitations/{invitation}", post(invite))
        .route("/invitations/{invitation}", delete(remove_invitation))
        .route("/studies", post(propose))
        .route("/studies/{study}", get(proposal).delete(withdraw))
        .route("/studies/{study}/approvals", get(approvals).post(approve))
        .route("/studies/{study}/roster", get(roster).post(start))
        .route("/studies/{study}/finished", post(finish))
        .route(
            "/studies/{study}/{sum}/{attempt}/{message}",
            get(ask).post(send),
        )
        .route(
            "/studies/{study}/{sum}/{attempt}/contributions/{position}",
            get(contribution),
        );
    Router::new()
        .route("/v1/health", get(health))
        .route("/v1/groups", post(create_group))
        .nest("/v1/groups/{group}", group)
        .with_state(Arc::new(app))
}

// Without a login.

/// Tells an operator that the program answers.
async fn health() -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn create_group(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    body: Body,
) -> Answer {
    app.stranger(peer, &headers)?;
    // The charter is hexadecimal text inside.
    let limit = 2 * Charter::LIMIT + SMALL;
    let new: NewGroup = app.read_json(&headers, body, limit).await?;
    if !app
        .creations
        .allow(app.source(peer, &headers), Instant::now())
    {
        return Err(ServerError::TooManyRequests.into());
    }
    app.service.create_group(&new).await?;
    Ok(done())
}

async fn charter(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path(group): Path<GroupId>,
) -> Answer {
    app.stranger(peer, &headers)?;
    Ok(bytes(app.service.charter(&group).await?))
}

async fn join(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path(group): Path<GroupId>,
    body: Body,
) -> Answer {
    app.stranger(peer, &headers)?;
    let (body, _permit) = app.read(&headers, body, JoinRequest::LIMIT).await?;
    app.service.join(&group, &body).await?;
    Ok(done())
}

async fn challenge(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path(group): Path<GroupId>,
) -> Answer {
    app.stranger(peer, &headers)?;
    let nonce = app.service.challenge(&group);
    Ok(json(&Challenge { nonce }))
}

async fn login(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path(group): Path<GroupId>,
    body: Body,
) -> Answer {
    app.stranger(peer, &headers)?;
    let login: Login = app.read_json(&headers, body, SMALL).await?;
    let token = app.service.login(&group, &login).await?;
    Ok(json(&Token {
        token: hex::encode(token),
    }))
}

// With a login.

async fn status(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path(group): Path<GroupId>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    Ok(json(&app.service.status(&caller).await?))
}

async fn list(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, list)): Path<(GroupId, ListId)>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    Ok(bytes(app.service.list(&caller, &list).await?))
}

async fn add_list(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path(group): Path<GroupId>,
    body: Body,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    let (body, _permit) = app.read(&headers, body, MemberList::LIMIT).await?;
    app.service.add_list(&caller, &body).await?;
    Ok(done())
}

async fn requests(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path(group): Path<GroupId>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    let documents = app.service.requests(&caller).await?;
    Ok(json(&Documents { documents }))
}

async fn invite(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, invitation)): Path<(GroupId, InvitationId)>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    app.service.invite(&caller, &invitation).await?;
    Ok(done())
}

async fn remove_invitation(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, invitation)): Path<(GroupId, InvitationId)>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    app.service.remove_invitation(&caller, &invitation).await?;
    Ok(done())
}

async fn propose(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path(group): Path<GroupId>,
    body: Body,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    let (body, _permit) = app.read(&headers, body, Proposal::LIMIT).await?;
    app.service.propose(&caller, &body).await?;
    Ok(done())
}

async fn proposal(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study)): Path<(GroupId, ProposalId)>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    Ok(bytes(app.service.proposal(&caller, &study).await?))
}

async fn withdraw(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study)): Path<(GroupId, ProposalId)>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    app.service.withdraw(&caller, &study).await?;
    Ok(done())
}

async fn approvals(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study)): Path<(GroupId, ProposalId)>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    let documents = app.service.approvals(&caller, &study).await?;
    Ok(json(&Documents { documents }))
}

async fn approve(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study)): Path<(GroupId, ProposalId)>,
    body: Body,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    let (body, _permit) = app.read(&headers, body, Approval::LIMIT).await?;
    app.service.approve(&caller, &study, &body).await?;
    Ok(done())
}

async fn roster(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study)): Path<(GroupId, ProposalId)>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    Ok(bytes(app.service.roster(&caller, &study).await?))
}

async fn start(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study)): Path<(GroupId, ProposalId)>,
    body: Body,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    let (body, _permit) = app.read(&headers, body, Roster::LIMIT).await?;
    app.service.start(&caller, &study, &body).await?;
    Ok(done())
}

async fn finish(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study)): Path<(GroupId, ProposalId)>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    app.service.finish(&caller, &study).await?;
    Ok(done())
}

fn find_sum(sum: &str, attempt: &str) -> Result<SumId, ServerError> {
    let name = format!("{sum}/{attempt}");
    SumId::ALL
        .into_iter()
        .find(|sum| sum.to_string() == name)
        .ok_or(ServerError::NotFound)
}

async fn send(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study, sum, attempt, message)): Path<(
        GroupId,
        ProposalId,
        String,
        String,
        String,
    )>,
    body: Body,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    let sum = find_sum(&sum, &attempt)?;
    let kind = Message::ALL
        .into_iter()
        .find(|kind| kind.name() == message)
        .ok_or(ServerError::NotFound)?;
    let limit = Service::message_limit(kind);
    let (body, _permit) = app.read(&headers, body, limit).await?;
    app.service
        .receive(&caller, &study, sum, kind, body.into())
        .await?;
    Ok(done())
}

async fn ask(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study, sum, attempt, message)): Path<(
        GroupId,
        ProposalId,
        String,
        String,
        String,
    )>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    let sum = find_sum(&sum, &attempt)?;
    let service = &app.service;
    let answer = match message.as_str() {
        "delivery" => service.delivery(&caller, &study, sum).await?,
        "contributors" => service.contributors(&caller, &study, sum).await?,
        "confirmations" => service.confirmations(&caller, &study, sum).await?,
        "opening" => service.opening(&caller, &study, sum).await?,
        _ => return Err(ServerError::NotFound.into()),
    };
    Ok(bytes(answer))
}

async fn contribution(
    State(app): Shared,
    ConnectInfo(peer): ConnectInfo<Peer>,
    headers: HeaderMap,
    Path((group, study, sum, attempt, position)): Path<(
        GroupId,
        ProposalId,
        String,
        String,
        usize,
    )>,
) -> Answer {
    let caller = app.caller(peer, &headers, &group)?;
    let sum = find_sum(&sum, &attempt)?;
    let permit = app
        .reserve(Service::message_limit(Message::Contribution))
        .await?;
    let answer = app
        .service
        .contribution(&caller, &study, sum, position)
        .await?;
    Ok(bytes(Bytes::from_owner(Reserved {
        bytes: answer,
        _permit: permit,
    })))
}
