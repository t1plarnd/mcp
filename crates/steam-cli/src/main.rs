//! `steam-cli` — standalone binary entry point (T036). Wires the
//! `steam-core` library to a `clap`-parsed terminal invocation and
//! enforces the stdout / stderr / exit-code contracts documented in
//! `contracts/cli-contract.md`.

mod args;
mod exit;
mod output;

use std::io::{self, Write};
use std::process;

use clap::Parser;
use steam_core::{
    ApiCredential, ErrorCategory, SteamClient, SteamError, SteamId, DEFAULT_BASE_URL,
};
use tracing_subscriber::EnvFilter;

use crate::args::{Args, Format};

const STEAM_API_KEY_ENV: &str = "STEAM_API_KEY";
const STEAM_API_BASE_URL_ENV: &str = "STEAM_API_BASE_URL";

#[tokio::main(flavor = "current_thread")]
async fn main() {
    install_panic_handler();
    let args = Args::parse();
    init_logging(args.verbose);

    let code = match run(&args).await {
        Ok(()) => 0,
        Err(category) => {
            let _ = writeln!(
                io::stderr(),
                "error: {}: {}",
                category.as_kebab(),
                category.message()
            );
            exit::exit_code(category)
        }
    };
    process::exit(code);
}

fn install_panic_handler() {
    // Top-level panic handler: bypass the default `101` exit, match the
    // `1` reserved by the CLI contract for "unexpected internal panic".
    std::panic::set_hook(Box::new(|info| {
        let _ = writeln!(io::stderr(), "error: internal panic: {info}");
        process::exit(1);
    }));
}

fn init_logging(verbose: bool) {
    let default_directive = if verbose { "debug" } else { "info" };
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_directive));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        .try_init();
}

async fn run(args: &Args) -> Result<(), ErrorCategory> {
    let steam_id = SteamId::parse(&args.steam_id)?;
    let credential = ApiCredential::from_env(STEAM_API_KEY_ENV)?;
    let base_url =
        std::env::var(STEAM_API_BASE_URL_ENV).unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
    let client = SteamClient::with_base_url(base_url).map_err(|e: SteamError| e.category)?;
    let owned = client
        .get_owned_games(&credential, &steam_id)
        .await
        .map_err(|e: SteamError| e.category)?;

    let stdout = io::stdout();
    let mut handle = stdout.lock();
    let write_result = match args.format {
        Format::Human => output::write_human(&mut handle, &owned),
        Format::Json => output::write_json(&mut handle, &owned),
    };
    // Tolerate `BrokenPipe` (common with `| head` etc); fail loudly on
    // anything else by panicking — handled by the top-level panic hook.
    if let Err(e) = write_result {
        if e.kind() != io::ErrorKind::BrokenPipe {
            panic!("stdout write failed: {e}");
        }
    }
    let _ = handle.flush();
    Ok(())
}
