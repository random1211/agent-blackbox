use std::io::{self, Write};
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde_json::Value;

use crate::shadow::Shadow;
use crate::{store, tasks};

/// Tool calls in the order the report numbers them.
pub fn steps(records: &[Value]) -> impl Iterator<Item = &Value> {
    records.iter().filter(|r| {
        matches!(
            r["event"]["hook_event_name"].as_str(),
            Some("PostToolUse" | "PostToolUseFailure")
        )
    })
}

pub fn list(project: &Path) -> Result<()> {
    let shadow = open(project)?;
    let records = store::latest(project)?;

    for task in tasks::build(&records).iter().filter(|t| !t.steps.is_empty()) {
        println!("Task {}: {}", task.number, task.title());

        for (number, record) in &task.steps {
            let event = &record["event"];
            let input = &event["tool_input"];
            let what = input["command"].as_str().or(input["file_path"].as_str()).unwrap_or("");
            let tool = event["tool_name"].as_str().unwrap_or("?");
            println!("{number:>3}  {tool}  {}", what.lines().next().unwrap_or(""));

            if let Some((before, after)) = snapshots(record) {
                for (status, path) in shadow.changed(before, after)? {
                    println!("       {status} {path}");
                }
            }
        }
    }
    Ok(())
}

pub fn diff(project: &Path, step: usize) -> Result<()> {
    let shadow = open(project)?;
    let records = store::latest(project)?;
    let (before, after) = at(&records, step)?;

    print!("{}", shadow.diff(before, after)?);
    Ok(())
}

pub fn undo(project: &Path, step: usize, file: &str, yes: bool) -> Result<()> {
    let shadow = open(project)?;
    let records = store::latest(project)?;
    let (before, _) = at(&records, step)?;

    let file = file.replace('\\', "/");
    let file = file.trim_start_matches("./");
    let now = shadow.snapshot()?;
    if !shadow.has(before, file) && !shadow.has(&now, file) {
        bail!("{file} isn't tracked, check the path with `agent-blackbox steps`");
    }

    println!("{file} goes back to how it was before step {step}. Later changes to it are dropped.");
    if confirm(yes)? {
        shadow.restore(before, file)?;
        finish(&shadow, &now)?;
    }
    Ok(())
}

pub fn rewind(project: &Path, step: Option<usize>, task: Option<usize>, to: Option<String>, yes: bool) -> Result<()> {
    let shadow = open(project)?;
    let target = match (step, task, to) {
        (_, _, Some(commit)) => commit,
        (_, Some(n), None) => {
            let records = store::latest(project)?;
            let all = tasks::build(&records);
            all.get(n.wrapping_sub(1))
                .and_then(|t| t.base)
                .map(str::to_string)
                .with_context(|| format!("task {n} has no snapshot to go back to"))?
        }
        (Some(step), None, None) => at(&store::latest(project)?, step)?.0.to_string(),
        _ => bail!("say which step or task, like `agent-blackbox rewind 3` or `rewind --task 2`"),
    };

    // saved first, so the rewind itself can be undone
    let now = shadow.snapshot()?;
    let changed = shadow.changed(&target, &now)?;
    if changed.is_empty() {
        println!("Nothing to change.");
        return Ok(());
    }

    for (status, path) in &changed {
        let action = match status {
            'A' => "delete ",
            'D' => "recreate",
            _ => "restore",
        };
        println!("{action}  {path}");
    }

    if confirm(yes)? {
        for (_, path) in &changed {
            shadow.restore(&target, path)?;
        }
        finish(&shadow, &now)?;
    }
    Ok(())
}

fn finish(shadow: &Shadow, previous: &str) -> Result<()> {
    shadow.snapshot()?;
    println!("Done. To undo this: agent-blackbox rewind --to {previous}");
    Ok(())
}

fn open(project: &Path) -> Result<Shadow> {
    Shadow::open(project).context("no snapshots here, run `agent-blackbox init` (needs git)")
}

fn snapshots(record: &Value) -> Option<(&str, &str)> {
    Some((record["before"].as_str()?, record["after"].as_str()?))
}

fn at(records: &[Value], step: usize) -> Result<(&str, &str)> {
    let record = step
        .checked_sub(1)
        .and_then(|i| steps(records).nth(i))
        .with_context(|| format!("there is no step {step}"))?;
    snapshots(record).with_context(|| format!("step {step} has no snapshot"))
}

pub fn confirm(yes: bool) -> Result<bool> {
    if yes {
        return Ok(true);
    }
    print!("Continue? [y/N] ");
    io::stdout().flush()?;

    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().eq_ignore_ascii_case("y"))
}
