use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use crate::config::Config;
use crate::listener::{Listener, Peer};
use crate::service::{Service, system_clock};
use crate::{http, report};

/// How long the server waits for open requests when it ends.
const GOODBYE: Duration = Duration::from_secs(10);

/// Runs the server until `stopped` has a value.
///
/// # Errors
///
/// Fails when the database, the certificate or the address cannot be used.
pub async fn serve(
    config: Config,
    stopped: impl Future<Output = std::io::Result<()>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let service = Arc::new(Service::new(&config, system_clock()).await?);
    let listener = Listener::bind(&config, |error| report(error)).await?;
    let router = http::router(Arc::clone(&service), &config);
    let Peer(address) = axum::serve::Listener::local_addr(&listener)?;
    report(format_args!("listens on {address}"));

    let (end, ending) = watch::channel(false);
    let ended = |mut ending: watch::Receiver<bool>| async move {
        // An error means that the sender is gone, which is also the end.
        let _ = ending.wait_for(|end| *end).await;
    };
    let app = router.into_make_service_with_connect_info::<Peer>();
    let server = axum::serve(listener, app).with_graceful_shutdown(ended(ending.clone()));
    tokio::select! {
        result = server => result?,
        () = service.run(|error| report(error)) => {}
        result = async {
            stopped.await?;
            report("ends");
            end.send_replace(true);
            tokio::time::sleep(GOODBYE).await;
            Ok::<_, std::io::Error>(())
        } => result?,
    }
    service.close().await;
    Ok(())
}
