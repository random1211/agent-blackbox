use serde_json::Value;

use super::{Flag, Severity};

pub fn check(tool: &str, event: &Value) -> Vec<Flag> {
    let input = &event["tool_input"];
    let path = input["file_path"].as_str().unwrap_or("a file");

    // values are already masked by now, so the placeholder is what we look for
    let flag = match tool {
        "Write" if masked(&input["content"]) => {
            Flag::new(Severity::Critical, "Secret written to a file", path)
        }
        "Edit" if added(input) => Flag::new(Severity::Critical, "Secret written to a file", path),
        "MultiEdit" if input["edits"].as_array().is_some_and(|e| e.iter().any(added)) => {
            Flag::new(Severity::Critical, "Secret written to a file", path)
        }
        "Bash" | "PowerShell" if masked(&input["command"]) => Flag::new(
            Severity::High,
            "Secret typed into a command",
            input["command"].as_str().unwrap_or(""),
        ),
        "Read" if event["tool_response"].to_string().contains("[redacted:") => {
            Flag::new(Severity::Medium, "Agent read a secret", path)
        }
        _ => return Vec::new(),
    };

    vec![flag]
}

fn masked(value: &Value) -> bool {
    value.as_str().is_some_and(|text| text.contains("[redacted:"))
}

fn added(edit: &Value) -> bool {
    masked(&edit["new_string"]) && !masked(&edit["old_string"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flags_new_secrets_only() {
        let new = json!({ "tool_input": { "old_string": "x", "new_string": "[redacted:aws]" } });
        let kept = json!({ "tool_input": {
            "old_string": "[redacted:aws]", "new_string": "[redacted:aws] # prod"
        } });

        assert_eq!(check("Edit", &new).len(), 1);
        assert!(check("Edit", &kept).is_empty());
    }
}
