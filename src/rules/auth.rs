use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{changes, Flag, Severity};

static GUARD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:require_?auth|require_?user|getServerSession|is_?authenticated|login_required|verify_?token|check_?permissions?|permission_classes|authorize|authenticate|jwt\.verify)\b")
        .unwrap()
});

pub fn check(tool: &str, event: &Value) -> Vec<Flag> {
    let count = |text: &str| GUARD.find_iter(text).count();

    // only a hint, a refactor can move the check somewhere else
    if changes(tool, event).iter().any(|(old, new)| count(new) < count(old)) {
        let path = event["tool_input"]["file_path"].as_str().unwrap_or("a file");
        return vec![Flag::new(Severity::High, "Auth check may be gone", path)];
    }

    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn notices_a_dropped_guard() {
        let event = json!({ "tool_input": {
            "old_string": "await requireAuth(req);\nsave();", "new_string": "save();"
        } });

        assert_eq!(check("Edit", &event).len(), 1);
    }
}
