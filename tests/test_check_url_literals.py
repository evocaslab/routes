"""Tests for scripts/quality/check_url_literals.py (the URL-literal ratchet consumers copy)."""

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


def test_a_bad_config_is_exit_2(tmp_path: Path) -> None:
    root = _repo(tmp_path, {"scripts/quality/url-literals.toml": "roots = []\n"})
    assert _run(root).returncode == 2


@pytest.mark.parametrize("flag", ["--help"])
def test_help_names_the_config(flag: str) -> None:
    assert "url-literals.toml" in _run(_ROOT, flag).stdout
