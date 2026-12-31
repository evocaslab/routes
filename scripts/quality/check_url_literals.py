#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
r"""Ratchet on URL path literals: a route path is named once, in the registry, never spelled elsewhere.

Usage:
    check_url_literals.py [--root DIR] [--config FILE] [--baseline FILE] [--lower] [--against REF]
                          [--format text|check-result]

Consumers copy this one file into `scripts/quality/` and run it as a gate stage. It counts the quoted strings that
start with one of the app's own roots (for example `"/api/"`), or template literals that start with one of its path
prefix variables (for example `${API}`), in every tracked source file outside the registry files, and compares each
file with a committed baseline (`count<TAB>path` lines, sorted). HQ practices/url-registry.md, "Ratchet".

Comment lines do not count, nor do the lines of a `#[cfg(test)] mod` block in a `.rs` file (tests pin the paths).

Config (TOML, default `scripts/quality/url-literals.toml`, see `docs/url-literals.example.toml`):

    roots = ["/api/", "/-/"]               # a literal starting with one of these (after a quote) is a path literal
    prefixes = ["API", "BASE"]             # optional: variables that hold a path root, as in `${API}items`
    suffixes = [".rs", ".ts", ".vue", ".js"]  # optional, default shown
    baseline = "scripts/quality/url-literals.baseline"    # optional, default shown
    [[exclude]]                            # files allowed to spell paths: the registry, tests, generated code
    pattern = '^src/routes\\.rs$'
    reason = "the registry"

- A file above its count fails. A file not listed has 0.
- A file below its count fails too, with "run --lower": slack would be refilled later.
- `--lower` rewrites the baseline down to the current counts; it refuses while any file is above its count and
  never adds a line. With no baseline file yet, the first `--lower` records the current counts.
- `--against REF` compares the baseline with its copy at REF (the target branch): a higher total or a path the
  copy does not list fails, unless git sees a rename. A deliberate exception is a hand edit with a `Gate-change:` line.

An `[[exclude]]` that matches no tracked source file is named on stderr as `skip-unused`; the exit code is the same.

`--format check-result` also prints `check-result/1` records (evocaslab/ommascore `docs/spec.md`) on stdout, one JSON
object per line: `url-literals` (one `pass`, or a `fail` per file off its count; `error` when the run cannot check),
`url-literals-exclude` (`info` per excluded file, with its reason), `url-literals-skip-unused` (`warn`) and, with
`--against`, `url-literals-baseline` (`unknown` when REF has no copy of the baseline). The subject is the name of the
root folder. Stderr and the exit code are those of the text run.

Exit 1 lists each problem on stderr; exit 2 means nothing was checked: a bad config or baseline, or git cannot list
the files.
"""

import argparse
import json
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path
from typing import Final

_CONFIG: Final[str] = "scripts/quality/url-literals.toml"
_BASELINE: Final[str] = "scripts/quality/url-literals.baseline"
_SUFFIXES: Final[tuple[str, ...]] = (".rs", ".ts", ".vue", ".js")

_CHECK: Final[str] = "url-literals"
# check-result/1 `weight` (how much a failure matters) and `confidence` (a line-based match is rarely wrong).
_WEIGHT: Final[int] = 50
_WARN_WEIGHT: Final[int] = 20
_CONFIDENCE: Final[int] = 80

# A line that is only a comment (`//`, `///`, `//!`, `/*`, ` *`) names a path in prose, not in code.
_COMMENT_STARTS: Final[tuple[str, ...]] = ("//", "/*", "*")


class ConfigError(Exception):
    """The config file is missing a key or has a bad value."""


@dataclass(frozen=True)
class Config:
    """What counts as a path literal and which files may spell one."""

    literal: re.Pattern[str]
    exclude: tuple[re.Pattern[str], ...]
    suffixes: tuple[str, ...]
    baseline: str
    reasons: tuple[str, ...]  # why each `exclude` pattern, in the same order


@dataclass(frozen=True)
class Record:
    """One `check-result/1` record, without the fields every record of a run shares."""

    check: str
    outcome: str
    weight: int
    confidence: int
    evidence: str
    file: str | None = None

    def render(self, subject: str) -> str:
        """The record as one JSON line."""
        fields: dict[str, object] = {
            "subject": subject,
            "check": self.check,
            "outcome": self.outcome,
            "weight": self.weight,
            "confidence": self.confidence,
            "checker": "routes/check_url_literals",
            "evidence": " ".join(self.evidence.split()),
        }
        if self.file is not None:
            fields["part"] = {"kind": "file", "id": self.file}
        return json.dumps(fields)


def load_config(path: Path) -> Config:
    """Read the TOML config; raise `ConfigError` when it is unusable."""
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as err:
        msg = f"{path}: {err}"
        raise ConfigError(msg) from err
    roots = _strings(data.get("roots"))
    if not roots:
        msg = f"{path}: `roots` must be a non-empty list of strings"
        raise ConfigError(msg)
    prefixes = _strings(data.get("prefixes"))
    if "prefixes" in data and not prefixes:
        msg = f"{path}: `prefixes` must be a non-empty list of strings"
        raise ConfigError(msg)
    starts = ["[\"'`](?:" + "|".join(re.escape(root) for root in roots) + ")"]
    starts += [re.escape(f"`${{{prefix}}}") for prefix in prefixes]
    literal = re.compile("|".join(starts))
    exclude: list[re.Pattern[str]] = []
    reasons: list[str] = []
    entries: list[object] = [*_list(data.get("exclude"))]
    for entry in entries:
        fields = _table(entry)
        pattern, reason = fields.get("pattern"), fields.get("reason")
        if not isinstance(pattern, str) or not isinstance(reason, str) or not reason:
            msg = f"{path}: each [[exclude]] needs a `pattern` and a `reason`"
            raise ConfigError(msg)
        try:
            exclude.append(re.compile(pattern))
        except re.PatternError as err:
            msg = f"{path}: bad `pattern` {pattern!r}: {err}"
            raise ConfigError(msg) from err
        reasons.append(reason)
    suffixes = tuple(_strings(data.get("suffixes")) or _SUFFIXES)
    baseline = data.get("baseline")
    baseline = baseline if isinstance(baseline, str) else _BASELINE
    return Config(literal, tuple(exclude), suffixes, baseline, tuple(reasons))


def _list(value: object) -> list[object]:
    """The items of a TOML array, or none."""
    return [*value] if isinstance(value, list) else []


def _table(value: object) -> dict[str, object]:
    """The fields of a TOML table, or none."""
    fields: dict[str, object] = {**value} if isinstance(value, dict) else {}
    return fields


def _strings(value: object) -> list[str]:
    """A TOML array of non-empty strings; empty when it is anything else."""
    items = _list(value)
    strings = [item for item in items if isinstance(item, str) and item]
    return strings if len(strings) == len(items) else []


def _git(root: Path, *args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    done = subprocess.run(  # noqa: S603 - fixed git command, no shell
        ["git", "-c", "core.fsmonitor=false", "-C", str(root), *args],  # noqa: S607 - git from PATH
        capture_output=True,
        text=True,
        check=False,
    )
    if check and done.returncode != 0:
        # git's own words say more than the command line that failed
        msg = done.stderr.strip() or f"git {args[0]} exited {done.returncode}"
        raise ConfigError(msg)
    return done


def _without_rust_tests(lines: list[str]) -> list[str]:
    """The lines outside `#[cfg(test)] mod` blocks.

    A block ends at the `}` with the indentation of its `mod` line, as rustfmt writes it. Anything else keeps being
    counted: an unclosed block is not skipped.
    """
    kept: list[str] = []
    held: list[str] = []
    closer: str | None = None
    marked = False
    for line in lines:
        text = line.strip()
        if closer is not None:
            held.append(line)
            if line.rstrip() == closer:
                held, closer = [], None
            continue
        if marked and re.match(r"(pub(\([^)]*\))? )?mod \w+ \{$", text):
            closer = line[: len(line) - len(line.lstrip())] + "}"
            marked = False
            continue
        marked = text == "#[cfg(test)]" or (marked and text.startswith("#["))
        kept.append(line)
    return kept + held


def _sources(root: Path, config: Config) -> list[str]:
    """The tracked files with a counted suffix, sorted."""
    return sorted(n for n in _git(root, "ls-files", "-z").stdout.split("\0") if n and n.endswith(config.suffixes))


def unused_excludes(root: Path, config: Config) -> list[str]:
    """The `[[exclude]]` patterns that match no tracked source file, in config order."""
    names = _sources(root, config)
    return [rule.pattern for rule in config.exclude if not any(rule.search(name) for name in names)]


def excluded(root: Path, config: Config) -> dict[str, str]:
    """The tracked source files an `[[exclude]]` leaves out, each with the reason of the first one that does."""
    found: dict[str, str] = {}
    for name in _sources(root, config):
        for rule, reason in zip(config.exclude, config.reasons, strict=True):
            if rule.search(name):
                found[name] = reason
                break
    return found


def counts(root: Path, config: Config) -> dict[str, int]:
    """Path literals per tracked source file, files with none left out."""
    found: dict[str, int] = {}
    for name in _sources(root, config):
        if any(rule.search(name) for rule in config.exclude):
            continue
        path = root / name
        if not path.is_file():
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        if name.endswith(".rs"):
            lines = _without_rust_tests(lines)
        count = sum(
            len(config.literal.findall(line)) for line in lines if not line.lstrip().startswith(_COMMENT_STARTS)
        )
        if count:
            found[name] = count
    return found


def parse_baseline(text: str) -> dict[str, int]:
    """The baseline text as path -> count."""
    entries: dict[str, int] = {}
    for line in text.splitlines():
        if line.strip():
            count, _, name = line.partition("\t")
            entries[name] = int(count)
    return entries


def render_baseline(entries: dict[str, int]) -> str:
    """The baseline text for the counts, sorted by path."""
    return "".join(f"{count}\t{name}\n" for name, count in sorted(entries.items()))


def differences(current: dict[str, int], baseline: dict[str, int]) -> dict[str, str]:
    """What is wrong with each file whose count differs from the baseline, sorted by path."""
    problems: dict[str, str] = {}
    for name in sorted(current.keys() | baseline.keys()):
        now, allowed = current.get(name, 0), baseline.get(name, 0)
        if now > allowed:
            problems[name] = f"{now} path literals, baseline {allowed}: name the route in the registry"
        elif now < allowed:
            problems[name] = f"{now} path literals, baseline {allowed}: run --lower"
    return problems


def compare(current: dict[str, int], baseline: dict[str, int]) -> list[str]:
    """One problem per file whose count differs from the baseline."""
    return [f"{name}: {problem}" for name, problem in differences(current, baseline).items()]


def guard(baseline: dict[str, int], target: dict[str, int]) -> list[str]:
    """Problems of a baseline that grew against the target branch's copy."""
    problems = [
        f"{name}: baseline line is new (the target has none)" for name in sorted(baseline.keys() - target.keys())
    ]
    if sum(baseline.values()) > sum(target.values()):
        problems.append(f"baseline total {sum(baseline.values())} is above the target's {sum(target.values())}")
    return problems


def _renames(root: Path, ref: str) -> dict[str, str]:
    """New path -> old path for the renames git sees between `ref` and the work tree."""
    pairs: dict[str, str] = {}
    for line in _git(root, "diff", "--name-status", "-M", ref, "--").stdout.splitlines():
        parts = line.split("\t")
        if parts[0].startswith("R") and len(parts) == 3:  # noqa: PLR2004 - status, old, new
            pairs[parts[2]] = parts[1]
    return pairs


def _target_copy(root: Path, ref: str, baseline_file: str) -> dict[str, int] | None:
    shown = _git(root, "show", f"{ref}:{baseline_file}", check=False)
    return parse_baseline(shown.stdout) if shown.returncode == 0 else None


class _Args(argparse.Namespace):
    root: Path = Path()
    config: str = _CONFIG
    baseline: str | None = None
    lower: bool = False
    against: str | None = None
    format: str = "text"


def _file_records(root: Path, config: Config, config_name: str, problems: dict[str, str]) -> list[Record]:
    """The records of the counts: what failed (or that nothing did), what was left out and the unused excludes."""
    records = [Record(_CHECK, "fail", _WEIGHT, _CONFIDENCE, problem, name) for name, problem in problems.items()]
    if not records:
        records = [Record(_CHECK, "pass", _WEIGHT, _CONFIDENCE, "every file is at its baseline count")]
    records += [
        Record(f"{_CHECK}-exclude", "info", 0, 100, f"excluded: {reason}", name)
        for name, reason in excluded(root, config).items()
    ]
    if unused := unused_excludes(root, config):
        listed = ", ".join(f"'{pattern}'" for pattern in unused)
        evidence = f"exclude matches no tracked source file: {listed}"
        records.append(Record(f"{_CHECK}-skip-unused", "warn", _WARN_WEIGHT, 100, evidence, config_name))
    return records


def _against(root: Path, ref: str, baseline_name: str, baseline: dict[str, int]) -> tuple[list[str], Record]:
    """The problems of the baseline against its copy at `ref`, and the record that says so."""
    check = f"{_CHECK}-baseline"
    target = _target_copy(root, ref, baseline_name)
    if target is None:
        return [], Record(check, "unknown", _WEIGHT, 0, f"no copy of {baseline_name} at {ref}: not compared")
    # A renamed file keeps the line it had on the target under its new name; one without a line gets none.
    renamed = _renames(root, ref)
    moved = {new: target[old] for new, old in renamed.items() if old in target}
    kept = {name: count for name, count in target.items() if name not in renamed.values()}
    problems = guard(baseline, kept | moved)
    evidence = "; ".join(problems) or f"the baseline did not grow against {ref}"
    return problems, Record(check, "fail" if problems else "pass", _WEIGHT, 100, evidence)


def _ratchet(args: _Args, records: list[Record]) -> int:
    """Compare or lower the counts, filling `records`; a run that cannot check raises."""
    root = args.root
    config = load_config(root / args.config)
    baseline_name = args.baseline or config.baseline
    baseline_path = root / baseline_name
    for pattern in unused_excludes(root, config):
        # A warning, not a failure: a copied config may list files the repo does not have yet.
        _ = sys.stderr.write(f"warning: exclude '{pattern}' matches no tracked source file (skip-unused)\n")
    current = counts(root, config)
    baseline = parse_baseline(baseline_path.read_text(encoding="utf-8")) if baseline_path.exists() else {}

    if args.lower:
        # No baseline yet: the first `--lower` records the current counts as the starting point.
        above = [] if not baseline_path.exists() else [p for p in compare(current, baseline) if "run --lower" not in p]
        if above:
            _ = sys.stderr.write("\n".join(above) + "\n--lower refuses while a file is above its count\n")
            return 1
        _ = baseline_path.write_text(render_baseline(current), encoding="utf-8")
        return 0

    per_file = differences(current, baseline)
    records += _file_records(root, config, args.config, per_file)
    problems = [f"{name}: {problem}" for name, problem in per_file.items()]
    if args.against:
        grown, record = _against(root, args.against, baseline_name, baseline)
        problems += grown
        records.append(record)
    if problems:
        _ = sys.stderr.write("\n".join(problems) + "\n")
        return 1
    return 0


def main(argv: list[str] | None = None) -> int:
    """Run the check; the exit code is 0 when the counts match the baseline."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    _ = parser.add_argument("--root", type=Path, default=Path.cwd(), help="the repo root (default: the cwd)")
    _ = parser.add_argument("--config", default=_CONFIG, help="config path, relative to the root")
    _ = parser.add_argument("--baseline", help="baseline path, relative to the root (default: from the config)")
    _ = parser.add_argument("--lower", action="store_true", help="lower the baseline to the current counts")
    _ = parser.add_argument("--against", metavar="REF", help="also compare the baseline with its copy at REF")
    _ = parser.add_argument(
        "--format", choices=("text", "check-result"), default="text", help="check-result: also print records on stdout"
    )
    args = parser.parse_args(argv, namespace=_Args())
    if args.lower and args.format != "text":
        parser.error("--lower writes the baseline, it prints no records")
    records: list[Record] = []
    try:
        code = _ratchet(args, records)
    except (ConfigError, OSError, ValueError) as err:
        why = str(err)
        _ = sys.stderr.write(f"{why}\n")
        records = [Record(_CHECK, "error", _WEIGHT, 0, why)]
        code = 2
    if args.format == "check-result":
        subject = args.root.resolve().name or str(args.root.resolve())
        _ = sys.stdout.write("".join(f"{record.render(subject)}\n" for record in records))
    return code


if __name__ == "__main__":
    sys.exit(main())
