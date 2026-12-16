use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::Value;

static TOKENS: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    [
        ("private-key", r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|\z)"),
        ("anthropic", r"sk-ant-[A-Za-z0-9_\-]{20,}"),
        ("openai", r"\bsk-(?:proj-)?[A-Za-z0-9_\-]{20,}"),
        ("github", r"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,})"),
        ("aws", r"\bAKIA[0-9A-Z]{16}\b"),
        ("google", r"\bAIza[0-9A-Za-z_\-]{35}"),
        ("slack", r"\bxox[abprs]-[0-9A-Za-z\-]{10,}"),
        ("jwt", r"\beyJ[\w\-]{10,}\.[\w\-]{10,}\.[\w\-]{10,}"),
    ]
    .into_iter()
    .map(|(kind, pattern)| (kind, Regex::new(pattern).unwrap()))
    .collect()
});

static ASSIGNMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)((?:api_?key|secret|token|passw(?:or)?d)\w*["']?\s*[:=]\s*["']?)([A-Za-z0-9_\-+/=!@#$%^&*]{8,})"#)
        .unwrap()
});

static URL_PASSWORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(://[^/\s:@]+:)([^/\s@]+)@").unwrap());

/// Masks every string in the event and returns the kinds of secrets found.
pub fn scrub(value: &mut Value) -> Vec<String> {
    let mut found = Vec::new();
    walk(value, &mut found);
    found.sort();
    found.dedup();
    found
}

fn walk(value: &mut Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => *text = mask_text(text, found),
        Value::Array(items) => items.iter_mut().for_each(|item| walk(item, found)),
        Value::Object(map) => map.values_mut().for_each(|item| walk(item, found)),
        _ => {}
    }
}

fn mask_text(text: &str, found: &mut Vec<String>) -> String {
    let mut out = text.to_string();

    for (kind, regex) in TOKENS.iter() {
        if regex.is_match(&out) {
            found.push(kind.to_string());
            out = regex.replace_all(&out, format!("[redacted:{kind}]")).into_owned();
        }
    }

    out = ASSIGNMENT
        .replace_all(&out, |caps: &Captures| {
            // no digits usually means it's code, like `token = readToken`
            if caps[2].chars().any(|c| c.is_ascii_digit()) {
                found.push("credential".into());
                format!("{}[redacted:credential]", &caps[1])
            } else {
                caps[0].to_string()
            }
        })
        .into_owned();

    if URL_PASSWORD.is_match(&out) {
        found.push("url-password".into());
        out = URL_PASSWORD
            .replace_all(&out, "${1}[redacted:url-password]@")
            .into_owned();
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn masks_nested_tokens() {
        // split so GitHub's push protection doesn't flag the fixture
        let key = concat!("ghp_", "abcdefghijklmnopqrstuvwxyz0123456789");
        let mut event = json!({ "tool_input": { "content": format!("key: {key}") } });

        assert_eq!(scrub(&mut event), ["github"]);
        assert!(!event.to_string().contains(key));
    }

    #[test]
    fn masks_env_lines_and_urls() {
        let mut event = json!(["DB_PASSWORD=hunter2hunter2", "postgres://me:s3cret@localhost/app"]);

        assert_eq!(scrub(&mut event), ["credential", "url-password"]);
        assert!(!event.to_string().contains("hunter2"));
        assert!(!event.to_string().contains("s3cret"));
    }

    #[test]
    fn leaves_ordinary_code_alone() {
        let mut event = json!("let token = read_token_from_disk();");

        assert!(scrub(&mut event).is_empty());
        assert_eq!(event, json!("let token = read_token_from_disk();"));
    }
}
