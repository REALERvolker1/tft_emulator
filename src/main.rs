use clap::Parser;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::format::FmtSpan;

fn main() {
    // Keep diagnostics off stdout: protocol Read responses are raw bytes and
    // must remain safe for hosts that consume the stream programmatically.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_span_events(FmtSpan::NEW)
        .try_init();

    let cli = tft_emulator::app::Cli::parse();
    if let Err(error) = tft_emulator::app::run(cli) {
        tracing::error!(%error, "tft emulator exited unsuccessfully");
        std::process::exit(1);
    }
}
