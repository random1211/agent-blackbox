# agent-blackbox

See everything your AI agent did, and what it broke. Then put it back.

It records your coding agent's actions, flags the risky ones, grades the session and lets you rewind.

![An example session: init, check, steps and rewind](docs/demo.svg)

## Try it

```
npx @random1211/agent-blackbox demo
```

This opens a sample report. Nothing in your project is touched.

Already used Claude Code in a project? See what it did before you installed anything:

```
npx @random1211/agent-blackbox scan
```

## Install

You need [Node.js](https://nodejs.org) 18 or newer, and **git for the rewind feature**.

```
cd your-project
npx @random1211/agent-blackbox init
```

Then use your agent as usual. To type just `agent-blackbox`, install it once with `npm i -g @random1211/agent-blackbox`. With Rust, you can also run `cargo install --git https://github.com/random1211/agent-blackbox`.

## Commands

| Command | What it does |
|---|---|
| `init` | Sets up hooks. Add `--agent claude`, `codex`, `cursor`, `copilot` or `opencode` for just one |
| `scan` | Checks past Claude Code sessions in this folder |
| `receipt` | What the agent did for a task, and whether to trust it. `--pr` prints text for a pull request. `--all` covers every agent and session |
| `live` | Local page showing every agent at once. `--also ../other-folder` adds another worktree |
| `team` | Which agent changed which file, and where two of them collided |
| `check` | Lists flags from the latest session |
| `report` | Timeline with search, diffs, receipts and a score card. `--session <id>` picks one |
| `sessions` | Lists every session with its agent and grade |
| `steps` | Lists tasks, steps and the files each step changed |
| `diff 7` | Shows what step 7 changed |
| `undo 7 --file src/auth.ts` | Puts one file back to how it was before step 7 |
| `rewind 7` | Puts the whole project back to before step 7. `rewind --task 2` goes back before a whole request. `rewind --agent codex` puts back only that agent's files |
| `alerts on` | Desktop notification for critical flags and stuck agents (macOS and Linux) |

Run each one as `npx @random1211/agent-blackbox <command>`.

## Receipts

Each request you give the agent becomes a task, and each task gets a receipt:

```
Task 1: add a coupon field to checkout
Changed   2 files, +14 -3
          M src/checkout.ts
          A src/config.ts
Verified  No: no tests or build were run
Review    src/config.ts: config or build file, not in the request
Flags     3
```

- **Verified** means a test or build command ran *after the last edit*, and didn't fail. It does not mean the tests cover your change.
- **Review** points at files that look unrelated to the request. They are hints, not verdicts.
- It also reports commands that failed three or more times and files edited five or more times.
- `receipt --pr` prints a description to paste into a pull request.

Tasks come from your prompts, which are saved with secrets masked. Cursor and OpenCode don't send them, so there a long pause starts a new task instead.

## Live view

`live` opens a page on your own machine only, behind a random link. Each agent gets a card with its current task, grade, receipt status and latest flags. It only shows things, it changes nothing. If two agents are active at once it says so, because they share your files and a change can land under the wrong step.

## Alerts

Off by default. `alerts on` sends a desktop notification for critical flags and when the same command fails four times in a row. It never blocks the agent.

## Works with

Claude Code, Codex, Cursor, Copilot CLI and OpenCode.

- Codex: run `/hooks` once and trust the hook.
- Copilot CLI reads the Claude settings file.
- The hook files contain a path from your machine, so don't commit them.

## What gets flagged

- Recursive deletes, force pushes, hard resets and downloads piped into a shell
- Secrets written to files, typed into commands or read by the agent
- `.env` access and files outside the project
- New packages
- Skipped or deleted tests
- Auth checks that may have been removed
- Changes to the recorder's own settings

Also: destructive infrastructure, database and cloud commands, disabled TLS checks, open database rules and wildcard CORS.

Add your own in `.blackboxrules`, one per line as `level | title | regex`:

```
high | Touched billing | stripe
```

To hide a flag, add part of its text to `.blackboxignore`, one per line.

## Rewind

**Needs git installed.** Without it, recording and reports still work.

Snapshots go into `.blackbox/shadow.git`. Your own repo and history are not touched. Before restoring, you see the list of files and get asked, and the command prints how to undo it.

It can't undo database changes, pushes or anything outside the project. Gitignored files, `.env`, `node_modules` and `target` are never saved. Edits you make while an agent is working may be counted in its step.

## Several agents at once

When more than one agent works on a project, or you use a worktree for each, agent-blackbox keeps them apart.

- **Who changed what:** `team` lists each agent and every file it changed. A file is credited from the agent's own tool call, so it stays right even when others work at the same time.
- **Collisions:** two sessions changing the same file within five minutes show up in `team`, `live`, the report and, with `alerts on`, as a notification. The same file changed in two different folders is flagged too, because it is likely to conflict when you merge. Nothing is ever blocked.
- **Undo one agent:** `rewind --agent codex` puts back only the files that agent changed. A file another agent changed afterwards is skipped and listed, so good work is not thrown away. It previews first, saves the current state and prints how to undo the undo.
- **Several folders:** add `--also ../app-2` to `team`, `live`, `receipt --all` or `rewind --agent` to cover other worktrees. Each folder needs its own `init`.
- **One summary:** `receipt --all` lists every agent, task, verification result, file count and collision, and `--pr` prints it for a pull request.

A shell command that changes files while another agent is active cannot be credited to anyone, unless the command names the file. Those changes are counted as shared and left alone by `rewind --agent`.

## Privacy

Everything stays on your machine. Secrets matching known patterns are masked in the logs. Rewind snapshots are plain copies of your files.

## Limits

- Detection is pattern matching. It reads wrapped commands, base64 and scripts the agent runs directly, but heavier obfuscation can slip past.
- "Verified" only says a test command passed. Scope hints are guesses.
- Shell commands run while another agent is active can only be credited when they name the file.
- Agents on other machines or in the cloud can't be seen.
- Alerts need macOS or Linux. Rewind needs git.

Check the diff before trusting a flag, or the lack of one.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). MIT license.

---

Developed with agentic tooling and maintained in the open.
