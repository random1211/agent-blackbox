use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;

pub fn latest(project: &Path) -> Result<Vec<Value>> {
    let newest = fs::read_dir(project.join(".blackbox"))
        .context("nothing recorded here yet, run `agent-blackbox init` first")?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "jsonl"))
        .max_by_key(|entry| entry.metadata().and_then(|meta| meta.modified()).ok())
        .context("no sessions recorded yet")?;

    // a half written last line is possible, so skip anything that won't parse
    Ok(fs::read_to_string(newest.path())?
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect())
}
