//! Turns each agent's hook payload into the Claude Code shape the rules read.

use serde_json::{json, Map, Value};

pub fn normalize(mut event: Value) -> Vec<Value> {
    if event["hook_event_name"] == "UserPromptSubmit" {
        return vec![event];
    }

    if event.get("cursor_version").is_some() {
        return cursor(event);
    }

    if let Some(result) = event.get("tool_result").cloned() {
        event["tool_response"] = result;
    }

    let tool = match event["tool_name"].as_str().unwrap_or("") {
        "bash" => "Bash",
        "powershell" => "PowerShell",
        "read" => "Read",
        "write" => "Write",
        "edit" => "Edit",
        other => other,
    }
    .to_string();

    let input = &event["tool_input"];
    let patch = input
        .as_str()
        .or(input["command"].as_str())
        .or(input["patchText"].as_str())
        .filter(|text| text.trim_start().starts_with("*** Begin Patch"));

    if let Some(patch) = patch {
        return from_patch(&event, patch);
    }

    if let Some(input) = event.get_mut("tool_input").and_then(Value::as_object_mut) {
        rename_keys(&tool, input);
    }
    event["tool_name"] = json!(tool);
    vec![event]
}

fn rename_keys(tool: &str, input: &mut Map<String, Value>) {
    let mut names = vec![
        ("filePath", "file_path"),
        ("file_text", "content"),
        ("old_str", "old_string"),
        ("new_str", "new_string"),
        ("oldString", "old_string"),
        ("newString", "new_string"),
    ];
    // `path` means a search folder for grep and glob
    if matches!(tool, "Read" | "Write" | "Edit") {
        names.push(("path", "file_path"));
    }

    for (from, to) in names {
        if !input.contains_key(to) {
            if let Some(value) = input.get(from).cloned() {
                input.insert(to.to_string(), value);
            }
        }
    }
}

fn call(base: &Value, tool: &str, input: Value) -> Value {
    let mut event = base.clone();
    event["hook_event_name"] = json!("PostToolUse");
    event["tool_name"] = json!(tool);
    event["tool_input"] = input;
    event
}

fn cursor(mut event: Value) -> Vec<Value> {
    event["session_id"] = event["conversation_id"].clone();

    match event["hook_event_name"].as_str().unwrap_or("") {
        "afterShellExecution" => {
            let mut out = call(&event, "Bash", json!({ "command": event["command"] }));
            out["tool_response"] = event["output"].clone();
            vec![out]
        }
        "afterFileEdit" => {
            let input = json!({ "file_path": event["file_path"], "edits": event["edits"] });
            vec![call(&event, "MultiEdit", input)]
        }
        "postToolUse" => {
            let input = &event["tool_input"];
            let Some(path) = input["file_path"].as_str().or(input["path"].as_str()) else {
                return Vec::new();
            };
            let mut out = match event["tool_name"].as_str() {
                Some("Read") => call(&event, "Read", json!({ "file_path": path })),
                Some("Delete") => call(&event, "Bash", json!({ "command": format!("rm {path}") })),
                _ => return Vec::new(),
            };
            out["tool_response"] = event["tool_output"].clone();
            vec![out]
        }
        // Cursor can also run our Claude hooks, which would log everything twice
        _ => Vec::new(),
    }
}

fn from_patch(base: &Value, patch: &str) -> Vec<Value> {
    let mut files: Vec<(&str, &str, Vec<(String, String)>)> = Vec::new();

    for line in patch.lines() {
        let header = ["Add", "Update", "Delete"].iter().find_map(|kind| {
            line.strip_prefix(&format!("*** {kind} File: "))
                .map(|path| (*kind, path.trim()))
        });

        if let Some((kind, path)) = header {
            files.push((kind, path, vec![Default::default()]));
            continue;
        }

        let Some((_, _, hunks)) = files.last_mut() else {
            continue;
        };
        if line.starts_with("@@") {
            hunks.push(Default::default());
            continue;
        }
        let Some((old, new)) = hunks.last_mut() else {
            continue;
        };

        let mut chars = line.chars();
        let sign = chars.next();
        let text = format!("{}\n", chars.as_str());
        match sign {
            Some('-') => old.push_str(&text),
            Some('+') => new.push_str(&text),
            Some(' ') => {
                old.push_str(&text);
                new.push_str(&text);
            }
            _ => {}
        }
    }

    files
        .into_iter()
        .map(|(kind, path, hunks)| match kind {
            "Add" => {
                let content: String = hunks.into_iter().map(|(_, new)| new).collect();
                call(base, "Write", json!({ "file_path": path, "content": content }))
            }
            "Delete" => call(base, "Bash", json!({ "command": format!("rm {path}") })),
            _ => {
                let edits: Vec<Value> = hunks
                    .into_iter()
                    .filter(|(old, new)| !old.is_empty() || !new.is_empty())
                    .map(|(old, new)| json!({ "old_string": old, "new_string": new }))
                    .collect();
                call(base, "MultiEdit", json!({ "file_path": path, "edits": edits }))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_patch_per_file() {
        let patch = "*** Begin Patch\n*** Update File: a.ts\n@@\n-await requireAuth();\n+run();\n*** Add File: b.ts\n+hi\n*** End Patch";
        let out = normalize(json!({ "tool_name": "apply_patch", "tool_input": { "command": patch } }));

        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["tool_input"]["edits"][0]["old_string"], "await requireAuth();\n");
        assert_eq!(out[1]["tool_input"]["content"], "hi\n");
    }

    #[test]
    fn reads_cursor_and_opencode_payloads() {
        let cursor = normalize(json!({
            "cursor_version": "1", "hook_event_name": "afterShellExecution", "command": "ls"
        }));
        let opencode = normalize(json!({ "tool_name": "read", "tool_input": { "filePath": ".env" } }));

        assert_eq!(cursor[0]["tool_input"]["command"], "ls");
        assert_eq!(opencode[0]["tool_name"], "Read");
        assert_eq!(opencode[0]["tool_input"]["file_path"], ".env");
    }
}
