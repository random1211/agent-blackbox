mod files;
mod secrets;
mod shell;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
}

pub struct Flag {
    pub severity: Severity,
    pub title: &'static str,
    pub detail: String,
}

impl Flag {
    fn new(severity: Severity, title: &'static str, detail: impl Into<String>) -> Self {
        Self { severity, title, detail: detail.into() }
    }
}

pub fn check(record: &Value) -> Vec<Flag> {
    let event = &record["event"];

    // PreToolUse also fires for calls that get denied, so only judge what ran
    let ran = matches!(
        event["hook_event_name"].as_str(),
        Some("PostToolUse" | "PostToolUseFailure")
    );
    if !ran {
        return Vec::new();
    }

    let root = Path::new(record["root"].as_str().unwrap_or("."));
    let tool = event["tool_name"].as_str().unwrap_or("");

    let mut flags = shell::check(tool, event);
    flags.extend(secrets::check(tool, event));
    flags.extend(files::check(tool, event, root));
    flags
}

pub fn print_latest(project: &Path) -> Result<()> {
    let latest = fs::read_dir(project.join(".blackbox"))
        .context("nothing recorded here yet, run `agent-blackbox init` first")?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "jsonl"))
        .max_by_key(|entry| entry.metadata().and_then(|meta| meta.modified()).ok())
        .context("no sessions recorded yet")?;

    let flags: Vec<Flag> = fs::read_to_string(latest.path())?
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .flat_map(|record| check(&record))
        .collect();

    for flag in &flags {
        let level = format!("{:?}", flag.severity).to_uppercase();
        println!("{level:<9} {}: {}", flag.title, flag.detail);
    }
    println!("{} flagged", flags.len());

    Ok(())
}
