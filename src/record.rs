use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use serde_json::{json, Value};

use crate::mask;

pub fn run() -> Result<()> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let event: Value = serde_json::from_str(&input)?;

    // cwd moves when the agent runs `cd`, the project dir doesn't
    let root = std::env::var_os("CLAUDE_PROJECT_DIR")
        .map(PathBuf::from)
        .or_else(|| event["cwd"].as_str().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    save(&root, event)
}

fn save(root: &Path, mut event: Value) -> Result<()> {
    let session: String = event["session_id"]
        .as_str()
        .unwrap_or("unknown")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();

    let secrets = mask::scrub(&mut event);
    let time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    let line = format!("{}\n", json!({
        "time": time,
        "root": root.display().to_string(),
        "secrets": secrets,
        "event": event,
    }));

    let dir = root.join(".blackbox");
    fs::create_dir_all(&dir)?;
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        fs::write(ignore, "*\n")?;
    }

    // one write per line, since parallel tool calls can log at the same time
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(format!("{session}.jsonl")))?
        .write_all(line.as_bytes())?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_one_line_per_event() {
        let root = std::env::temp_dir().join(format!("blackbox-record-{}", std::process::id()));
        let event = json!({ "session_id": "../abc-1", "tool_name": "Bash" });

        save(&root, event.clone()).unwrap();
        save(&root, event).unwrap();

        let log = fs::read_to_string(root.join(".blackbox/abc-1.jsonl")).unwrap();
        assert_eq!(log.lines().count(), 2);
        fs::remove_dir_all(root).unwrap();
    }
}
