#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
r"""Ratchet on URL path literals: a route path is named once, in the registry, never spelled elsewhere.

Usage:
    check_url_literals.py [--root DIR] [--config FILE] [--baseline FILE] [--lower] [--against REF]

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

Exit 1 lists each problem on stderr; exit 2 is a config error.
"""

import argparse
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
    entries: list[object] = [*_list(data.get("exclude"))]
    for entry in entries:
        fields = _table(entry)
        pattern, reason = fields.get("pattern"), fields.get("reason")
        if not isinstance(pattern, str) or not isinstance(reason, str) or not reason:
            msg = f"{path}: each [[exclude]] needs a `pattern` and a `reason`"
            raise ConfigError(msg)
        exclude.append(re.compile(pattern))
    suffixes = tuple(_strings(data.get("suffixes")) or _SUFFIXES)
    baseline = data.get("baseline")
    return Config(literal, tuple(exclude), suffixes, baseline if isinstance(baseline, str) else _BASELINE)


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
    return subprocess.run(  # noqa: S603 - fixed git command, no shell
        ["git", "-c", "core.fsmonitor=false", "-C", str(root), *args],  # noqa: S607 - git from PATH
        capture_output=True,
        text=True,
        check=check,
    )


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


def compare(current: dict[str, int], baseline: dict[str, int]) -> list[str]:
    """One problem per file whose count differs from the baseline."""
    problems: list[str] = []
    for name in sorted(current.keys() | baseline.keys()):
        now, allowed = current.get(name, 0), baseline.get(name, 0)
        if now > allowed:
            problems.append(f"{name}: {now} path literals, baseline {allowed}: name the route in the registry")
        elif now < allowed:
            problems.append(f"{name}: {now} path literals, baseline {allowed}: run --lower")
    return problems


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


def main(argv: list[str] | None = None) -> int:
    """Run the check; the exit code is 0 when the counts match the baseline."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    _ = parser.add_argument("--root", type=Path, default=Path.cwd(), help="the repo root (default: the cwd)")
    _ = parser.add_argument("--config", default=_CONFIG, help="config path, relative to the root")
    _ = parser.add_argument("--baseline", help="baseline path, relative to the root (default: from the config)")
    _ = parser.add_argument("--lower", action="store_true", help="lower the baseline to the current counts")
    _ = parser.add_argument("--against", metavar="REF", help="also compare the baseline with its copy at REF")
    args = parser.parse_args(argv, namespace=_Args())
    root = args.root
    try:
        config = load_config(root / args.config)
    except ConfigError as err:
        _ = sys.stderr.write(f"{err}\n")
        return 2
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

    problems = compare(current, baseline)
    if args.against:
        target = _target_copy(root, args.against, baseline_name)
        if target is not None:
            # A renamed file keeps the line it had on the target under its new name; one without a line gets none.
            renamed = _renames(root, args.against)
            moved = {new: target[old] for new, old in renamed.items() if old in target}
            kept = {name: count for name, count in target.items() if name not in renamed.values()}
            problems += guard(baseline, kept | moved)
    if problems:
        _ = sys.stderr.write("\n".join(problems) + "\n")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
