//! Accepts connections and adds TLS to them.
//!
//! `rustls` does all the cryptography. This file only moves its bytes to and from the socket, and closes connections that are silent.

use std::io::{self, Read, Write};
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, ready};
use std::time::Duration;

use axum::extract::connect_info::Connected;
use axum::serve::IncomingStream;
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{Instant, Sleep, sleep, timeout};

use crate::config::{Config, Tls};
use crate::limits::{Connections, HANDSHAKE, Place, Source};

/// How often the server reads the certificate files again, because another program renews them.
const RELOAD: Duration = Duration::from_secs(60 * 60);
/// How long the server waits after it could not accept a connection, for example because there are too many open files.
const RETRY: Duration = Duration::from_millis(500);

/// Why the server cannot use a certificate.
#[derive(Debug, thiserror::Error)]
pub enum CertificateError {
    /// A file is missing or is not in PEM form.
    #[error("a certificate file cannot be read: {0}")]
    File(#[from] rustls::pki_types::pem::Error),
    /// The certificate and the key do not work together.
    #[error("the certificate cannot be used: {0}")]
    Certificate(#[from] rustls::Error),
}

fn read_certificate(files: &Tls) -> Result<Arc<ServerConfig>, CertificateError> {
    let chain =
        CertificateDer::pem_file_iter(&files.certificate)?.collect::<Result<Vec<_>, _>>()?;
    let key = PrivateKeyDer::from_pem_file(&files.key)?;
    let mut config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(chain, key)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

/// Gives `rustls` a socket that says "would block" and wakes the task later.
struct Socket<'a, 'b> {
    stream: &'a mut TcpStream,
    context: &'a mut Context<'b>,
}

fn blocking<T>(poll: Poll<io::Result<T>>) -> io::Result<T> {
    match poll {
        Poll::Ready(result) => result,
        Poll::Pending => Err(io::ErrorKind::WouldBlock.into()),
    }
}

impl Read for Socket<'_, '_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut buffer = ReadBuf::new(buffer);
        blocking(Pin::new(&mut *self.stream).poll_read(self.context, &mut buffer))?;
        Ok(buffer.filled().len())
    }
}

impl Write for Socket<'_, '_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        blocking(Pin::new(&mut *self.stream).poll_write(self.context, bytes))
    }

    fn flush(&mut self) -> io::Result<()> {
        blocking(Pin::new(&mut *self.stream).poll_flush(self.context))
    }
}

/// Changes "would block" back to a task that waits.
fn waiting<T>(result: io::Result<T>) -> Poll<io::Result<T>> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Poll::Pending,
        result => Poll::Ready(result),
    }
}

/// Sends everything that `rustls` has ready.
fn send(
    tls: &mut ServerConnection,
    stream: &mut TcpStream,
    context: &mut Context<'_>,
) -> Poll<io::Result<()>> {
    while tls.wants_write() {
        let sent = ready!(waiting(tls.write_tls(&mut Socket { stream, context })))?;
        if sent == 0 {
            return Poll::Ready(Err(io::ErrorKind::WriteZero.into()));
        }
    }
    Poll::Ready(Ok(()))
}

/// One connection, with or without TLS.
pub struct Connection {
    stream: TcpStream,
    tls: Option<Box<ServerConnection>>,
    silence: Pin<Box<Sleep>>,
    most_silence: Duration,
    _place: Place,
}

impl Connection {
    async fn open(
        stream: TcpStream,
        tls: Option<Arc<ServerConfig>>,
        most_silence: Duration,
        place: Place,
    ) -> io::Result<Self> {
        // Messages are complete when they are written, so a wait for more bytes only costs time.
        stream.set_nodelay(true)?;
        let tls = tls
            .map(ServerConnection::new)
            .transpose()
            .map_err(io::Error::other)?
            .map(Box::new);
        let mut connection = Self {
            stream,
            tls,
            silence: Box::pin(sleep(most_silence)),
            most_silence,
            _place: place,
        };
        std::future::poll_fn(|context| connection.handshake(context)).await?;
        Ok(connection)
    }

    fn handshake(&mut self, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        let Some(tls) = &mut self.tls else {
            return Poll::Ready(Ok(()));
        };
        while tls.is_handshaking() {
            let stream = &mut self.stream;
            ready!(waiting(tls.complete_io(&mut Socket { stream, context })))?;
        }
        send(tls, &mut self.stream, context)
    }

    /// Ends a connection where nothing moves, and starts the time again when something moved.
    fn watch<T>(
        &mut self,
        context: &mut Context<'_>,
        result: Poll<io::Result<T>>,
    ) -> Poll<io::Result<T>> {
        if result.is_ready() {
            let end = Instant::now() + self.most_silence;
            self.silence.as_mut().reset(end);
            return result;
        }
        ready!(self.silence.as_mut().poll(context));
        Poll::Ready(Err(io::ErrorKind::TimedOut.into()))
    }

    fn receive(
        &mut self,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let Some(tls) = &mut self.tls else {
            return Pin::new(&mut self.stream).poll_read(context, buffer);
        };
        if buffer.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        loop {
            match tls.reader().read(buffer.initialize_unfilled()) {
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                result => {
                    buffer.advance(result?);
                    return Poll::Ready(Ok(()));
                }
            }
            let stream = &mut self.stream;
            ready!(waiting(tls.read_tls(&mut Socket { stream, context })))?;
            let processed = tls.process_new_packets();
            // An answer of the protocol, such as an alert. If it has to wait, the next write sends it.
            if let Poll::Ready(sent) = send(tls, &mut self.stream, context) {
                sent?;
            }
            processed.map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        }
    }

    fn transmit(&mut self, context: &mut Context<'_>, bytes: &[u8]) -> Poll<io::Result<usize>> {
        let Some(tls) = &mut self.tls else {
            return Pin::new(&mut self.stream).poll_write(context, bytes);
        };
        loop {
            // The buffer of `rustls` has a limit, and it takes nothing when it is full.
            let taken = tls.writer().write(bytes)?;
            let sent = send(tls, &mut self.stream, context)?;
            if taken > 0 || bytes.is_empty() {
                return Poll::Ready(Ok(taken));
            }
            ready!(sent);
        }
    }

    fn deliver(&mut self, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        if let Some(tls) = &mut self.tls {
            ready!(send(tls, &mut self.stream, context))?;
        }
        Pin::new(&mut self.stream).poll_flush(context)
    }
}

impl AsyncRead for Connection {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let result = self.receive(context, buffer);
        self.watch(context, result)
    }
}

impl AsyncWrite for Connection {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = self.transmit(context, bytes);
        self.watch(context, result)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        let result = self.deliver(context);
        self.watch(context, result)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        if let Some(tls) = &mut self.tls {
            // It only has an effect the first time.
            tls.send_close_notify();
        }
        let result = match self.deliver(context) {
            Poll::Ready(Ok(())) => Pin::new(&mut self.stream).poll_shutdown(context),
            result => result,
        };
        self.watch(context, result)
    }
}

/// The address of the other side of a connection.
#[derive(Clone, Copy, Debug)]
pub struct Peer(pub SocketAddr);

impl Connected<IncomingStream<'_, Listener>> for Peer {
    fn connect_info(stream: IncomingStream<'_, Listener>) -> Self {
        *stream.remote_addr()
    }
}

/// Accepts connections in the background. A slow start of one connection does not stop the other ones.
pub struct Listener {
    ready: mpsc::Receiver<(Connection, Peer)>,
    address: SocketAddr,
    task: JoinHandle<()>,
}

/// Why the server cannot listen.
#[derive(Debug, thiserror::Error)]
pub enum ListenError {
    /// The certificate is wrong.
    #[error(transparent)]
    Certificate(#[from] CertificateError),
    /// The address cannot be used.
    #[error("the server cannot listen on its address: {0}")]
    Address(#[from] io::Error),
}

impl Listener {
    /// Starts to listen. It calls `report` when the certificate files stop working.
    ///
    /// # Errors
    ///
    /// Fails when the address or the certificate cannot be used.
    pub async fn bind(
        config: &Config,
        report: impl Fn(&CertificateError) + Send + 'static,
    ) -> Result<Self, ListenError> {
        Self::start(TcpListener::bind(config.listen).await?, config, report)
    }

    /// Starts to accept the connections of a socket that is already open. The socket replaces the listen address of the configuration.
    ///
    /// # Errors
    ///
    /// Fails when the certificate cannot be used.
    pub fn start(
        listener: TcpListener,
        config: &Config,
        report: impl Fn(&CertificateError) + Send + 'static,
    ) -> Result<Self, ListenError> {
        let mut tls = config.tls.as_ref().map(read_certificate).transpose()?;
        let files = config.tls.clone();
        let address = listener.local_addr()?;
        let limits = config.limits;
        // Every connection has the address of the proxy when there is one.
        let most_per_address = if config.behind_proxy {
            limits.connections
        } else {
            limits.connections_per_address
        };
        let connections = Connections::new(limits.connections, most_per_address);
        let most_silence = Duration::from_secs(limits.idle_seconds.max(1));
        let (sender, ready) = mpsc::channel(1);
        let task = tokio::spawn(async move {
            let mut read = Instant::now();
            loop {
                let Ok((stream, peer)) = listener.accept().await else {
                    sleep(RETRY).await;
                    continue;
                };
                if let Some(files) = files.as_ref().filter(|_| read.elapsed() >= RELOAD) {
                    read = Instant::now();
                    match read_certificate(files) {
                        Ok(new) => tls = Some(new),
                        Err(error) => report(&error),
                    }
                }
                let Some(place) = connections.enter(Source::from(peer.ip())) else {
                    continue;
                };
                let open = Connection::open(stream, tls.clone(), most_silence, place);
                let sender = sender.clone();
                tokio::spawn(async move {
                    // A connection that cannot start only matters to the other side.
                    if let Ok(Ok(connection)) = timeout(HANDSHAKE, open).await {
                        let _ = sender.send((connection, Peer(peer))).await;
                    }
                });
            }
        });
        Ok(Self {
            ready,
            address,
            task,
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl axum::serve::Listener for Listener {
    type Io = Connection;
    type Addr = Peer;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.ready.recv().await {
            Some(connection) => connection,
            // The task only ends together with this value.
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        Ok(Peer(self.address))
    }
}
