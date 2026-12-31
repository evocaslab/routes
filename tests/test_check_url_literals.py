"""Tests for scripts/quality/check_url_literals.py (the URL-literal ratchet consumers copy)."""

import json
import subprocess
import sys
from pathlib import Path
from typing import Final

import pytest

_ROOT: Final[Path] = Path(__file__).resolve().parent.parent
_SCRIPT: Final[Path] = _ROOT / "scripts" / "quality" / "check_url_literals.py"
_CONFIG: Final[str] = """roots = ["/api/", "/-/"]

[[exclude]]
pattern = '^src/routes\\.rs$'
reason = "the registry"
"""


def _repo(tmp_path: Path, files: dict[str, str]) -> Path:
    for name, text in {"scripts/quality/url-literals.toml": _CONFIG, **files}.items():
        path = tmp_path / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text, encoding="utf-8")
    for cmd in (["init", "-q"], ["add", "-A"]):
        _ = subprocess.run(["git", "-C", str(tmp_path), *cmd], check=True, capture_output=True)  # noqa: S603, S607
    return tmp_path


def _run(root: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(  # noqa: S603 - the script under test, no shell
        [sys.executable, str(_SCRIPT), "--root", str(root), *args],
        capture_output=True,
        text=True,
        check=False,
    )


def test_registry_comments_and_other_suffixes_are_not_counted(tmp_path: Path) -> None:
    root = _repo(
        tmp_path,
        {
            "src/routes.rs": 'pub const A: &str = "/api/v1/a";\n',
            "src/lib.rs": '// "/api/v1/a" in prose\nlet x = routes::A;\n',
            "notes.md": '"/api/v1/a"\n',
        },
    )
    assert _run(root).returncode == 0


def test_a_new_literal_fails_and_is_named(tmp_path: Path) -> None:
    root = _repo(tmp_path, {"src/app.rs": 'let u = "/api/v1/a"; let v = "/-/b";\n'})
    result = _run(root)
    assert result.returncode == 1
    assert "src/app.rs: 2 path literals, baseline 0" in result.stderr


def test_first_lower_records_then_the_check_passes_and_a_drop_demands_lower(tmp_path: Path) -> None:
    root = _repo(tmp_path, {"src/app.rs": 'a("/api/x"); b("/api/y");\n'})
    assert _run(root, "--lower").returncode == 0
    assert (root / "scripts/quality/url-literals.baseline").read_text() == "2\tsrc/app.rs\n"
    assert _run(root).returncode == 0
    _ = (root / "src/app.rs").write_text('a("/api/x");\n', encoding="utf-8")
    assert _run(root).returncode == 1
    assert _run(root, "--lower").returncode == 0
    assert _run(root).returncode == 0


def test_lower_refuses_while_a_file_is_above_its_count(tmp_path: Path) -> None:
    root = _repo(tmp_path, {"src/app.rs": 'a("/api/x");\n'})
    assert _run(root, "--lower").returncode == 0
    _ = (root / "src/app.rs").write_text('a("/api/x"); b("/api/y");\n', encoding="utf-8")
    assert _run(root, "--lower").returncode == 1


def test_a_rename_moves_a_baseline_line_but_adds_none(tmp_path: Path) -> None:
    body = "".join(f"let a{i} = {i};\n" for i in range(20))
    root = _repo(tmp_path, {"src/old.rs": f'{body}a("/api/x");\n', "src/clean.rs": body.replace("a", "b")})
    assert _run(root, "--lower").returncode == 0
    commit = ["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "base"]
    for cmd in (["add", "-A"], commit, ["mv", "src/old.rs", "src/new.rs"]):
        _ = subprocess.run(["git", "-C", str(root), *cmd], check=True, capture_output=True)  # noqa: S603, S607
    baseline = root / "scripts/quality/url-literals.baseline"
    _ = baseline.write_text("1\tsrc/new.rs\n", encoding="utf-8")
    assert _run(root, "--against", "HEAD").returncode == 0

    # The literal moves into a renamed file that had no line: the total is unchanged, the line is new.
    _ = subprocess.run(["git", "-C", str(root), "mv", "src/clean.rs", "src/other.rs"], check=True, capture_output=True)  # noqa: S603, S607
    _ = (root / "src/new.rs").write_text(body, encoding="utf-8")
    with (root / "src/other.rs").open("a", encoding="utf-8") as file:
        _ = file.write('a("/api/x");\n')
    _ = baseline.write_text("1\tsrc/other.rs\n", encoding="utf-8")
    result = _run(root, "--against", "HEAD")
    assert result.returncode == 1
    assert "src/other.rs: baseline line is new" in result.stderr


def test_a_template_literal_on_a_listed_prefix_counts(tmp_path: Path) -> None:
    root = _repo(
        tmp_path,
        {
            "scripts/quality/url-literals.toml": _CONFIG.replace('"/-/"]\n', '"/-/"]\nprefixes = ["API"]\n'),
            "src/app.ts": "get(`${API}items/${id}`); get(`${APIX}y`); get(`${name}/z`);\n",
        },
    )
    assert "src/app.ts: 1 path literals" in _run(root).stderr


def test_a_written_out_address_counts_with_the_example_roots(tmp_path: Path) -> None:
    example = (_ROOT / "docs" / "url-literals.example.toml").read_text(encoding="utf-8")
    root = _repo(
        tmp_path,
        {
            "scripts/quality/url-literals.toml": example,
            "src/app.ts": '// see "https://example.org"\nopen("https://example.org/a"); get("http://x/y");\n',
        },
    )
    assert "src/app.ts: 2 path literals" in _run(root).stderr


def test_rust_test_modules_are_not_counted(tmp_path: Path) -> None:
    source = """const A: &str = "/api/a";
#[cfg(test)]
#[rustfmt::skip]
mod tests {
    fn f() {
        g("/api/b");
    }
}
const C: &str = "/api/c";
"""
    root = _repo(tmp_path, {"src/app.rs": source})
    assert "src/app.rs: 2 path literals" in _run(root).stderr


def test_an_unclosed_test_module_and_a_cfg_test_item_still_count(tmp_path: Path) -> None:
    root = _repo(
        tmp_path,
        {
            "src/open.rs": '#[cfg(test)]\nmod tests {\n    g("/api/a");\n',
            "src/item.rs": '#[cfg(test)]\nconst A: &str = "/api/b";\nmod real {\n    g("/api/c");\n}\n',
        },
    )
    stderr = _run(root).stderr
    assert "src/open.rs: 1 path literals" in stderr
    assert "src/item.rs: 2 path literals" in stderr


@pytest.mark.parametrize("lower", [(), ("--lower",)])
def test_an_exclude_that_matches_no_file_is_named_without_failing(tmp_path: Path, lower: tuple[str, ...]) -> None:
    config = f"{_CONFIG}\n[[exclude]]\npattern = '^gone/'\nreason = \"moved\"\n"
    # A file without a counted suffix excludes nothing; a pattern two entries share is used by both.
    config += "\n[[exclude]]\npattern = '^notes'\nreason = \"prose\"\n"
    config += "\n[[exclude]]\npattern = 'routes'\nreason = \"the registry, again\"\n"
    files = {"scripts/quality/url-literals.toml": config, "src/routes.rs": "", "notes.md": ""}
    result = _run(_repo(tmp_path, files), *lower)
    assert result.returncode == 0
    assert result.stderr.splitlines() == [
        "warning: exclude '^gone/' matches no tracked source file (skip-unused)",
        "warning: exclude '^notes' matches no tracked source file (skip-unused)",
    ]


def test_an_empty_prefix_list_is_exit_2(tmp_path: Path) -> None:
    root = _repo(tmp_path, {"scripts/quality/url-literals.toml": 'roots = ["/api/"]\nprefixes = []\n'})
    assert _run(root).returncode == 2


def test_a_bad_config_is_exit_2(tmp_path: Path) -> None:
    root = _repo(tmp_path, {"scripts/quality/url-literals.toml": "roots = []\n"})
    assert _run(root).returncode == 2


def _records(result: subprocess.CompletedProcess[str]) -> list[dict[str, object]]:
    """The check-result/1 records on stdout; every line is one, with the required fields."""
    records: list[dict[str, object]] = [json.loads(line) for line in result.stdout.splitlines()]
    for record in records:
        assert {"subject", "check", "outcome", "weight", "confidence", "evidence", "checker"} <= set(record)
    return records


def _summary(records: list[dict[str, object]]) -> list[tuple[object, object, object]]:
    return [(r["check"], r["outcome"], r.get("part")) for r in records]


def _file(name: str) -> dict[str, str]:
    return {"kind": "file", "id": name}


def test_records_of_a_clean_run_name_what_was_left_out(tmp_path: Path) -> None:
    root = _repo(tmp_path, {"src/routes.rs": 'const A: &str = "/api/a";\n', "src/lib.rs": "let x = 1;\n"})
    result = _run(root, "--format", "check-result")
    assert result.returncode == 0
    records = _records(result)
    assert _summary(records) == [
        ("url-literals", "pass", None),
        ("url-literals-exclude", "info", _file("src/routes.rs")),
    ]
    assert records[1]["evidence"] == "excluded: the registry"
    assert {r["subject"] for r in records} == {tmp_path.name}


def test_records_name_each_file_off_its_count_and_an_unused_exclude(tmp_path: Path) -> None:
    config = f"{_CONFIG}\n[[exclude]]\npattern = '^gone/'\nreason = \"moved\"\n"
    files = {"scripts/quality/url-literals.toml": config, "src/a.rs": 'a("/api/x");\n', "src/b.rs": 'b("/-/y");\n'}
    result = _run(_repo(tmp_path, files), "--format", "check-result")
    assert result.returncode == 1
    records = _records(result)
    assert _summary(records) == [
        ("url-literals", "fail", _file("src/a.rs")),
        ("url-literals", "fail", _file("src/b.rs")),
        ("url-literals-skip-unused", "warn", _file("scripts/quality/url-literals.toml")),
    ]
    assert "'^gone/'" in str(records[2]["evidence"])
    assert "src/a.rs: 1 path literals" in result.stderr


@pytest.mark.parametrize(("ref", "outcome"), [("HEAD", "pass"), ("no-such-ref", "unknown")])
def test_records_say_whether_the_baseline_was_compared(tmp_path: Path, ref: str, outcome: str) -> None:
    root = _repo(tmp_path, {"scripts/quality/url-literals.baseline": ""})
    commit = ["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "base"]
    _ = subprocess.run(["git", "-C", str(root), *commit], check=True, capture_output=True)  # noqa: S603, S607
    result = _run(root, "--format", "check-result", "--against", ref)
    assert result.returncode == 0
    assert ("url-literals-baseline", outcome, None) in _summary(_records(result))


def test_records_of_a_grown_baseline_fail(tmp_path: Path) -> None:
    root = _repo(tmp_path, {"scripts/quality/url-literals.baseline": ""})
    commit = ["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "base"]
    _ = subprocess.run(["git", "-C", str(root), *commit], check=True, capture_output=True)  # noqa: S603, S607
    _ = (root / "scripts/quality/url-literals.baseline").write_text("1\tsrc/a.rs\n", encoding="utf-8")
    result = _run(root, "--format", "check-result", "--against", "HEAD")
    assert result.returncode == 1
    assert ("url-literals-baseline", "fail", None) in _summary(_records(result))


@pytest.mark.parametrize(
    "files",
    [
        {"scripts/quality/url-literals.toml": "roots = []\n"},
        {"scripts/quality/url-literals.toml": 'roots = ["/api/"]\n[[exclude]]\npattern = "("\nreason = "r"\n'},
        {"scripts/quality/url-literals.baseline": "many\tsrc/a.rs\n"},
    ],
)
def test_a_run_that_cannot_check_is_exit_2_with_an_error_record(tmp_path: Path, files: dict[str, str]) -> None:
    result = _run(_repo(tmp_path, files), "--format", "check-result")
    assert result.returncode == 2
    records = _records(result)
    assert [(r["check"], r["outcome"], r["confidence"]) for r in records] == [("url-literals", "error", 0)]
    assert "Traceback" not in result.stderr


def test_a_folder_that_is_no_git_repo_is_exit_2(tmp_path: Path) -> None:
    config = tmp_path / "scripts" / "quality" / "url-literals.toml"
    config.parent.mkdir(parents=True)
    _ = config.write_text(_CONFIG, encoding="utf-8")
    result = _run(tmp_path, "--format", "check-result")
    assert result.returncode == 2
    assert [r["outcome"] for r in _records(result)] == ["error"]


def test_lower_writes_no_records(tmp_path: Path) -> None:
    root = _repo(tmp_path, {"src/a.rs": 'a("/api/x");\n'})
    assert _run(root, "--lower", "--format", "check-result").returncode == 2
    assert not (root / "scripts/quality/url-literals.baseline").exists()


@pytest.mark.parametrize("flag", ["--help"])
def test_help_names_the_config(flag: str) -> None:
    assert "url-literals.toml" in _run(_ROOT, flag).stdout
