//! How a request reaches the server. Tests put another transport here, to cut connections.

use std::error::Error;
use std::io;
use std::time::Duration;

use url::Url;

/// How long a new connection can take.
const CONNECT: Duration = Duration::from_secs(15);
/// How long the server can be silent.
const SILENCE: Duration = Duration::from_secs(60);
/// How long a request can take with its answer. A server that sends one byte from time to time cannot stop the program.
const TOTAL: Duration = Duration::from_secs(300);

/// What a request does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    /// Reads something.
    Get,
    /// Adds something.
    Post,
    /// Removes something.
    Delete,
}

/// One request to the server.
#[derive(Clone, Debug)]
pub struct Request {
    /// What it does.
    pub method: Method,
    /// The complete address.
    pub url: Url,
    /// The proof of the login.
    pub token: Option<String>,
    /// The content.
    pub body: Vec<u8>,
    /// The most bytes that the answer can have.
    pub limit: usize,
}

/// The answer of the server.
#[derive(Clone, Debug)]
pub struct Response {
    /// The status code of HTTP.
    pub status: u16,
    /// The content.
    pub body: Vec<u8>,
}

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    /// The server cannot be reached, or the connection ended.
    #[error("the server cannot be reached")]
    Unreachable,
    /// The certificate of the server is not valid for this computer.
    #[error("the certificate of the server is not trusted")]
    Untrusted,
    /// The answer has more bytes than any valid one.
    #[error("the answer of the server is too large")]
    TooLarge,
    /// The certificate or another setting of the connection is not valid.
    #[error("the connection cannot be prepared")]
    Setup,
}

/// Sends requests.
pub trait Transport: Send + Sync {
    /// Sends one request and waits for the answer.
    fn send(
        &self,
        request: Request,
    ) -> impl Future<Output = Result<Response, TransportError>> + Send;
}

/// Says why a request has no answer. The error of the library can contain the address, so only the kind stays.
fn without_answer(error: &reqwest::Error) -> TransportError {
    let mut next = error.source();
    while let Some(error) = next {
        if let Some(rustls::Error::InvalidCertificate(_)) = error.downcast_ref() {
            return TransportError::Untrusted;
        }
        // An error of the system does not list the one inside as its source.
        next = match error.downcast_ref::<io::Error>().map(io::Error::get_ref) {
            Some(Some(inside)) => Some(inside),
            _ => error.source(),
        };
    }
    TransportError::Unreachable
}

/// The network.
#[derive(Clone, Debug)]
pub struct Network(reqwest::Client);

impl Network {
    /// Prepares the connections. It trusts the certificates of the system, and also `certificate` (PEM) when somebody gives one for a server of their own.
    ///
    /// # Errors
    ///
    /// Fails when the certificate cannot be read.
    pub fn new(certificate: Option<&[u8]>) -> Result<Self, TransportError> {
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT)
            .read_timeout(SILENCE)
            .timeout(TOTAL);
        if let Some(certificate) = certificate {
            let certificates = reqwest::Certificate::from_pem_bundle(certificate)
                .map_err(|_| TransportError::Setup)?;
            builder = builder.tls_certs_merge(certificates);
        }
        builder.build().map(Self).map_err(|_| TransportError::Setup)
    }
}

impl Transport for Network {
    async fn send(&self, request: Request) -> Result<Response, TransportError> {
        let method = match request.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Delete => reqwest::Method::DELETE,
        };
        let mut builder = self.0.request(method, request.url).body(request.body);
        if let Some(token) = request.token {
            builder = builder.bearer_auth(token);
        }
        let mut response = builder
            .send()
            .await
            .map_err(|error| without_answer(&error))?;
        let limit = request.limit;
        if response
            .content_length()
            .is_some_and(|length| usize::try_from(length).map_or(true, |length| length > limit))
        {
            return Err(TransportError::TooLarge);
        }
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| TransportError::Unreachable)?
        {
            if body.len() + chunk.len() > limit {
                return Err(TransportError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Response {
            status: response.status().as_u16(),
            body,
        })
    }
}
