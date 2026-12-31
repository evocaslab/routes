# claude/unused-exclude

## What changed

`check_url_literals.py` names an `[[exclude]]` that matches no tracked source file (`skip-unused`), as a warning on
stderr; the exit code is unchanged.

## Tests

`tests/test_check_url_literals.py`, with and without `--lower`.

Part of HQ item `B-261224-checker-rules-and-fixes-one-shape` (gap G).
