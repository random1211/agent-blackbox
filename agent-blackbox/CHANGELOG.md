# Changelog

## 0.4.2

- `team`: which agent changed which file, and where two of them collided
- `rewind --agent <name>`: put back only one agent's files, skipping anything another agent changed afterwards
- `--also <folder>` on `team`, `live`, `receipt --all` and `rewind --agent` for several worktrees
- `receipt --all`: one summary across every agent and session
- Collision warnings in `live`, the report and `alerts`
- `rm` is only flagged where a command runs, so `grep 'rm -rf' docs` no longer trips it
- Test runs are only recognised at the start of a command, so `pip install pytest-cov` no longer counts as one

## 0.4.1

- Tasks, receipts, `rewind --task`, `live` and `alerts`
