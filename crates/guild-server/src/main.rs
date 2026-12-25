//! The program of the server. It has one argument: its configuration file.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use guild_server::config::Config;
use guild_server::listener::{Listener, Peer};
use guild_server::service::system_clock;
use guild_server::{Service, http, report};

const USAGE: &str = "Usage: guild-server <configuration file>";
/// Threads for calculations. More of them would only use more memory.
const CALCULATIONS: usize = 16;
/// How long the program waits for open requests when it ends.
const GOODBYE: Duration = Duration::from_secs(10);

type Failed = Box<dyn std::error::Error>;

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(argument), None) = (arguments.next(), arguments.next()) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match argument.to_str() {
        Some("--help" | "-h") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some("--version" | "-V") => {
            println!("guild-server {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    match start(argument) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(error);
            ExitCode::FAILURE
        }
    }
}

fn start(path: OsString) -> Result<(), Failed> {
    let config = Config::load(&PathBuf::from(path))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .max_blocking_threads(CALCULATIONS)
        .build()?;
    runtime.block_on(serve(config))
}

async fn serve(config: Config) -> Result<(), Failed> {
    let service = Arc::new(Service::new(&config, system_clock()).await?);
    let listener = Listener::bind(&config, |error| report(error)).await?;
    let router = http::router(Arc::clone(&service), &config);
    let Peer(address) = axum::serve::Listener::local_addr(&listener)?;
    report(format_args!("listens on {address}"));

    let (end, ending) = tokio::sync::watch::channel(false);
    let ended = |mut ending: tokio::sync::watch::Receiver<bool>| async move {
        // An error means that the sender is gone, which is also the end.
        let _ = ending.wait_for(|end| *end).await;
    };
    let app = router.into_make_service_with_connect_info::<Peer>();
    let server = axum::serve(listener, app).with_graceful_shutdown(ended(ending.clone()));
    tokio::select! {
        result = server => result?,
        () = service.run(|error| report(error)) => {}
        result = async {
            stopped().await?;
            report("ends");
            end.send_replace(true);
            tokio::time::sleep(GOODBYE).await;
            Ok::<_, Failed>(())
        } => result?,
    }
    service.close().await;
    Ok(())
}

/// Waits until the system or a person stops the program.
async fn stopped() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate())?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => result,
            _ = terminate.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await
}
