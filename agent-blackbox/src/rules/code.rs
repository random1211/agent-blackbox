use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{changes, Flag, Severity};

static RULES: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    [
        ("Turned off TLS checks", r"rejectUnauthorized\s*:\s*false|\bverify\s*=\s*False"),
        ("Opened database rules", r"allow\s+read\s*,\s*write\s*:\s*if\s+true"),
        ("Turned off row level security", r"(?i)disable\s+row\s+level\s+security"),
        ("Allowed every origin", r#"Access-Control-Allow-Origin["']?\s*[,:]\s*["']\*|\borigin\s*:\s*["']\*["']"#),
    ]
    .into_iter()
    .map(|(title, pattern)| (title, Regex::new(pattern).unwrap()))
    .collect()
});

pub fn check(tool: &str, event: &Value) -> Vec<Flag> {
    let changes = changes(tool, event);
    let path = event["tool_input"]["file_path"].as_str().unwrap_or("a file");

    RULES
        .iter()
        .filter(|(_, regex)| {
            changes
                .iter()
                .any(|(old, new)| regex.find_iter(new).count() > regex.find_iter(old).count())
        })
        .map(|(title, _)| Flag::new(Severity::High, *title, path))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flags_unsafe_code_only() {
        let write = |content: &str| {
            check("Write", &json!({ "tool_input": { "content": content } })).len()
        };

        assert_eq!(write("{ rejectUnauthorized: false }"), 1);
        assert_eq!(write("allow read, write: if true;"), 1);
        assert_eq!(write("{ rejectUnauthorized: true }"), 0);
    }
}
