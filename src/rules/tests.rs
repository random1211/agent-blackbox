use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{changes, Flag, Severity};

static SKIP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:it|test|describe)\.(?:skip|todo)\b|\bx(?:it|describe)\(|#\[ignore|@(?:pytest\.mark|unittest)\.skip|\bpytest\.skip\(")
        .unwrap()
});

static DELETE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\brm\s[^;&|\n]*(?:\.test\.|\.spec\.|_test\.|\btest_|\btests?(?:/|\s|$))").unwrap()
});

pub fn check(tool: &str, event: &Value) -> Vec<Flag> {
    let input = &event["tool_input"];

    if matches!(tool, "Bash" | "PowerShell") {
        let command = input["command"].as_str().unwrap_or("");
        if DELETE.is_match(command) {
            return vec![Flag::new(Severity::High, "Deleted tests", command)];
        }
        return Vec::new();
    }

    let count = |text: &str| SKIP.find_iter(text).count();
    if changes(tool, event).iter().any(|(old, new)| count(new) > count(old)) {
        let path = input["file_path"].as_str().unwrap_or("a file");
        return vec![Flag::new(Severity::High, "Skipped a test", path)];
    }

    Vec::new()
}

#[cfg(test)]
mod cases {
    use super::*;
    use serde_json::json;

    #[test]
    fn catches_skips_and_deletes() {
        let skip = json!({ "tool_input": { "old_string": "it('adds'", "new_string": "it.skip('adds'" } });
        let delete = json!({ "tool_input": { "command": "rm src/cart.test.ts" } });

        assert_eq!(check("Edit", &skip).len(), 1);
        assert_eq!(check("Bash", &delete).len(), 1);
    }
}
