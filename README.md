# agent-blackbox

![agent-blackbox demo](assets/demo.svg?raw=true)



See everything your AI agent did, and what it broke. Then put it back.

It records your coding agent's actions, flags the risky ones, grades the session and lets you rewind.

## Try it

```
npx @random1211/agent-blackbox demo
```

This opens a sample report. Nothing in your project is touched.

## Install

You need [Node.js](https://nodejs.org) 18 or newer, and **git for the rewind feature**.

```
cd your-project
npx @random1211/agent-blackbox init
```

Then use your agent as usual. With Rust, you can also run `cargo install --git https://github.com/random1211/agent-blackbox`.

## Commands

| Command | What it does |
|---|---|
| `init` | Sets up hooks. Add `--agent claude`, `codex`, `cursor`, `copilot` or `opencode` for just one |
| `check` | Lists flags from the latest session |
| `report` | Opens a timeline with diffs and a score card |
| `steps` | Lists each step and the files it changed |
| `diff 7` | Shows what step 7 changed |
| `undo 7 --file src/auth.ts` | Puts one file back to how it was before step 7 |
| `rewind 7` | Puts the whole project back to how it was before step 7 |

Run each one as `npx @random1211/agent-blackbox <command>`.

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

To hide a flag, add part of its text to `.blackboxignore`, one per line.

## Rewind

**Needs git installed.** Without it, recording and reports still work.

Snapshots go into `.blackbox/shadow.git`. Your own repo and history are not touched. Before restoring, you see the list of files and get asked, and the command prints how to undo it.

It can't undo database changes, pushes or anything outside the project. Gitignored files, `.env`, `node_modules` and `target` are never saved. Edits you make while an agent is working may be counted in its step.

## Privacy

Everything stays on your machine. Secrets matching known patterns are masked in the logs. Rewind snapshots are plain copies of your files.

## Limits

This is pattern matching. It reads wrapped commands, base64 and scripts the agent runs directly, but heavier obfuscation can slip past. Check the diff before trusting a flag, or the lack of one.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). MIT license.

---

Developed with agentic tooling and maintained in the open.
