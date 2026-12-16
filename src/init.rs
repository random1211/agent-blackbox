use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{json, Value};

const EVENTS: [&str; 5] = [
    "SessionStart",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "SessionEnd",
];

pub fn run(project: &Path) -> Result<()> {
    // local settings, because the binary path is different on every machine
    let path = project.join(".claude/settings.local.json");

    let mut settings: Value = if path.exists() {
        serde_json::from_str(&fs::read_to_string(&path)?)
            .with_context(|| format!("{} isn't valid JSON, leaving it alone", path.display()))?
    } else {
        json!({})
    };

    let exe = std::env::current_exe()?.display().to_string().replace('\\', "/");
    add_hooks(&mut settings, &format!("\"{exe}\" record"))?;

    fs::create_dir_all(project.join(".claude"))?;
    fs::write(&path, serde_json::to_string_pretty(&settings)? + "\n")?;

    println!("Recording is on. Logs will show up in .blackbox/");
    Ok(())
}

fn add_hooks(settings: &mut Value, command: &str) -> Result<()> {
    let hooks = settings
        .as_object_mut()
        .context("settings should be a JSON object")?
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("\"hooks\" should be an object")?;

    for event in EVENTS {
        let groups = hooks
            .entry(event)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .with_context(|| format!("hooks.{event} should be a list"))?;

        remove_ours(groups);

        let mut group = json!({ "hooks": [{ "type": "command", "command": command }] });
        if event.contains("ToolUse") {
            group["matcher"] = json!("*");
        }
        groups.push(group);
    }

    Ok(())
}

// running init twice, or after moving the binary, shouldn't double-log
fn remove_ours(groups: &mut Vec<Value>) {
    groups.retain_mut(|group| {
        let Some(list) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
            return true;
        };
        list.retain(|hook| {
            !hook["command"]
                .as_str()
                .is_some_and(|c| c.contains("agent-blackbox") && c.ends_with(" record"))
        });
        !list.is_empty()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_other_hooks_and_does_not_duplicate() {
        let mut settings = json!({
            "hooks": { "PreToolUse": [{ "hooks": [{ "type": "command", "command": "lint.sh" }] }] }
        });

        add_hooks(&mut settings, "\"/bin/agent-blackbox\" record").unwrap();
        add_hooks(&mut settings, "\"/bin/agent-blackbox\" record").unwrap();

        let groups = settings["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0]["hooks"][0]["command"], "lint.sh");
    }
}
