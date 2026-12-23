# claude/drop-copied-scripts

## Removed

- The HQ scripts copied here that nothing needs: Claude session launch (`scripts/claude/`), the backlog check, and the
  question and manual-action helpers, with their hook, tests and the `tmux` need.

## Changed

- `cc-*` and `docs-backlog*` stay as `n/a` recipes; `docs-questions*` and `docs-actions*` call `gh` directly.
  `scripts/docs/chores.py` stays: `just docs-chores` calls it with `docs/CHORES.md`.

Closes hq backlog item `B-261223-drop-copied-scripts-routes`.
