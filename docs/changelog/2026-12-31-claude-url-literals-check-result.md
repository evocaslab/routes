# claude/url-literals-check-result

## What changed

`check_url_literals.py --format check-result` prints `check-result/1` records on stdout; stderr and the exit code are
those of the text run. A run that cannot check (a bad `pattern` or baseline, a folder git cannot list) now exits 2 with
one line on stderr, in the text run too, instead of a traceback and exit 1.

## Tests

`tests/test_check_url_literals.py`: the records of a clean, a failing and an unable run, and of `--against`.

Part of HQ item `B-261224-checker-rules-and-fixes-one-shape` (gap R).
