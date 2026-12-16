# agent-blackbox

See everything your AI agent did, and what it broke.

It records what Claude Code does in your project, flags the risky steps and gives the session a grade.

## Try it

```
npx agent-blackbox demo
```

## Use it

```
npx agent-blackbox init      # once per project
npx agent-blackbox check     # flags in the terminal
npx agent-blackbox report    # timeline with diffs
```

With Rust: `cargo install --git https://github.com/YOUR_USERNAME/agent-blackbox`

## What gets flagged

- Recursive deletes, force pushes, hard resets, downloads piped into a shell
- Secrets written to files, typed into commands or read by the agent
- `.env` access and files outside the project
- New packages
- Skipped or deleted tests
- Auth checks that may have been removed

## Privacy

Everything stays on your machine, in `.blackbox/`. Secrets that match known patterns are masked before saving.

## Limits

This is pattern matching. It will miss obfuscated commands, can't see inside scripts the agent runs and will sometimes flag harmless things. Look at the diff before trusting a flag, or the lack of one.

---

Developed with agentic tooling and maintained in the open.
