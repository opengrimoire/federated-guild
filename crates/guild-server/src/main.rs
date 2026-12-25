//! The program of the server. It has one argument: its configuration file.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use guild_server::config::Config;
use guild_server::{report, serve};

const USAGE: &str = "Usage: guild-server <configuration file>";
/// Threads for calculations. More of them would only use more memory.
const CALCULATIONS: usize = 16;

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

fn start(path: OsString) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::load(&PathBuf::from(path))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .max_blocking_threads(CALCULATIONS)
        .build()?;
    runtime.block_on(serve(config, stopped()))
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
