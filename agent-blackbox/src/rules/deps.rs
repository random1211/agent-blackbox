use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{Flag, Severity};

static INSTALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:(?:npm|pnpm|bun)\s+(?:install|i|add)|yarn\s+add|pip3?\s+install|cargo\s+add)\b([^;&|<>\n]*)")
        .unwrap()
});

pub fn check(tool: &str, event: &Value) -> Vec<Flag> {
    if !matches!(tool, "Bash" | "PowerShell") {
        return Vec::new();
    }
    let command = event["tool_input"]["command"].as_str().unwrap_or("");

    INSTALL
        .captures_iter(command)
        .flat_map(|caps| packages(caps.get(1).map_or("", |m| m.as_str())))
        .map(|name| Flag::new(Severity::Medium, "Installed a new package", name))
        .collect()
}

fn packages(args: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut words = args.split_whitespace();

    while let Some(word) = words.next() {
        if matches!(word, "-r" | "-c" | "-e" | "--requirement" | "--features" | "-F") {
            words.next();
        } else if !word.starts_with(['-', '.', '/']) && word.parse::<u8>().is_err() {
            names.push(word.trim_matches(['"', '\'']).to_string());
        }
    }

    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn found(command: &str) -> Vec<String> {
        check("Bash", &json!({ "tool_input": { "command": command } }))
            .into_iter()
            .map(|flag| flag.detail)
            .collect()
    }

    #[test]
    fn names_new_packages() {
        assert_eq!(found("npm i -D left-pad zod"), ["left-pad", "zod"]);
        assert_eq!(found("cargo add serde --features derive"), ["serde"]);
        assert!(found("npm install").is_empty());
        assert!(found("pip install -r requirements.txt 2>&1").is_empty());
    }
}
