mod adapt;
mod demo;
mod history;
mod init;
mod mask;
mod record;
mod report;
mod rules;
mod score;
mod shadow;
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
    Init {
        #[arg(long, value_enum, default_value = "all")]
        agent: init::Agent,
    },
    /// Show what got flagged in the latest session
    Check,
    /// Open a timeline of the latest session
    Report,
    /// Open a sample report, no agent needed
    Demo,
    /// List steps and the files each one changed
    Steps,
    /// Show what a step changed
    Diff { step: usize },
    /// Put one file back to how it was before a step
    Undo {
        step: usize,
        #[arg(long)]
        file: String,
        #[arg(long)]
        yes: bool,
    },
    /// Put the whole project back to how it was before a step
    Rewind {
        step: Option<usize>,
        /// A snapshot id, printed after an undo
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        yes: bool,
    },
    /// Save one hook event from stdin
    #[command(hide = true)]
    Record,
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Init { agent } => init::run(&std::env::current_dir()?, agent),
        Command::Check => rules::print_latest(&std::env::current_dir()?),
        Command::Report => report::run(&std::env::current_dir()?),
        Command::Demo => demo::run(),
        Command::Steps => history::list(&std::env::current_dir()?),
        Command::Diff { step } => history::diff(&std::env::current_dir()?, step),
        Command::Undo { step, file, yes } => {
            history::undo(&std::env::current_dir()?, step, &file, yes)
        }
        Command::Rewind { step, to, yes } => {
            history::rewind(&std::env::current_dir()?, step, to, yes)
        }
        Command::Record => {
            // a broken logger should never get in the agent's way
            if let Err(err) = record::run() {
                eprintln!("agent-blackbox: {err:#}");
            }
            Ok(())
        }
    }
}
