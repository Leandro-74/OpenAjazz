use clap::Parser;
use openjazz_core::ids;

/// Diagnostic CLI for OpenAjazz.
#[derive(Debug, Parser)]
#[command(
    name = "openjazzctl",
    version,
    about = "Diagnostic CLI for OpenAjazz",
    long_about = "OpenAjazz is an open-source Linux configuration tool for AJAZZ mice. \
                  The backend and CLI are under active development."
)]
struct Cli {}

fn main() {
    env_logger::init();

    let _cli = Cli::parse();

    println!(
        "OpenAjazz backend is under development. Supported links: \
         {:04x}:{:04x} (2.4 GHz receiver), {:04x}:{:04x}/{:04x}/{:04x} (USB cable).",
        ids::RECEIVER_VID,
        ids::RECEIVER_PID,
        ids::AJAZZ_VID,
        ids::WIRED_PIDS[0],
        ids::WIRED_PIDS[1],
        ids::WIRED_PIDS[2],
    );
}
