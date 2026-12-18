mod adapt;
mod alerts;
mod demo;
mod history;
mod init;
mod live;
mod mask;
mod receipt;
mod record;
mod report;
mod rules;
mod scan;
mod score;
mod shadow;
mod store;
mod tasks;
mod team;

use std::path::PathBuf;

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
    /// Open a timeline of a session, the latest by default
    Report {
        #[arg(long)]
        session: Option<String>,
    },
    /// List every recorded session
    Sessions,
    /// Check past Claude Code sessions in this folder, no init needed
    Scan,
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
        /// Go back to before a whole task instead
        #[arg(long)]
        task: Option<usize>,
        /// Put back only the files one agent changed, like `--agent codex`
        #[arg(long)]
        agent: Option<String>,
        /// Other project folders to include, such as another worktree
        #[arg(long)]
        also: Vec<PathBuf>,
        /// A snapshot id, printed after an undo
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        yes: bool,
    },
    /// What the agent did for a task, and whether it can be trusted
    Receipt {
        task: Option<usize>,
        /// Print only the text to paste into a pull request
        #[arg(long)]
        pr: bool,
        /// One summary across every agent and session
        #[arg(long)]
        all: bool,
        /// Other project folders to include, such as another worktree
        #[arg(long)]
        also: Vec<PathBuf>,
    },
    /// Which agent changed which file, and where they collided
    Team {
        #[arg(long)]
        also: Vec<PathBuf>,
    },
    /// Watch every agent in a local web page
    Live {
        /// Other project folders to include, such as another worktree
        #[arg(long)]
        also: Vec<PathBuf>,
    },
    /// Desktop alerts for critical flags and stuck agents
    Alerts { mode: alerts::Mode },
    /// Save one hook event from stdin
    #[command(hide = true)]
    Record,
}

fn main() -> anyhow::Result<()> {
    let cwd = std::env::current_dir()?;

    match Cli::parse().command {
        Command::Init { agent } => init::run(&cwd, agent),
        Command::Check => rules::print_latest(&cwd),
        Command::Report { session } => report::run(&cwd, session.as_deref()),
        Command::Sessions => store::print_all(&cwd),
        Command::Scan => scan::run(&cwd),
        Command::Demo => demo::run(),
        Command::Steps => history::list(&cwd),
        Command::Diff { step } => history::diff(&cwd, step),
        Command::Undo { step, file, yes } => history::undo(&cwd, step, &file, yes),
        Command::Receipt { task, pr, all, also } => {
            if all {
                team::combined(&team::roots(&cwd, &also), pr)
            } else {
                receipt::print(&cwd, task, pr)
            }
        }
        Command::Team { also } => team::print(&team::roots(&cwd, &also)),
        Command::Live { also } => live::run(&team::roots(&cwd, &also)),
        Command::Alerts { mode } => alerts::set(&cwd, mode),
        Command::Rewind { step, task, agent, also, to, yes } => match agent {
            Some(agent) => team::rewind_agent(&team::roots(&cwd, &also), &agent, yes),
            None => history::rewind(&cwd, step, task, to, yes),
        },
        Command::Record => {
            // a broken logger should never get in the agent's way
            if let Err(err) = record::run() {
                eprintln!("agent-blackbox: {err:#}");
            }
            Ok(())
        }
    }
}
