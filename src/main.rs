mod init;
mod mask;
mod record;
mod report;
mod rules;
mod store;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about = "See everything your AI agent did, and what it broke.")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Add the recording hooks to this project
    Init,
    /// Show what got flagged in the latest session
    Check,
    /// Open a timeline of the latest session
    Report,
    /// Save one hook event from stdin
    #[command(hide = true)]
    Record,
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Init => init::run(&std::env::current_dir()?),
        Command::Check => rules::print_latest(&std::env::current_dir()?),
        Command::Report => report::run(&std::env::current_dir()?),
        Command::Record => {
            // a broken logger should never get in the agent's way
            if let Err(err) = record::run() {
                eprintln!("agent-blackbox: {err:#}");
            }
            Ok(())
        }
    }
}
