"""Tests for scripts/setup/setup-check.sh."""

import shutil
import subprocess
from pathlib import Path
from typing import Final

_ROOT: Final[Path] = Path(__file__).resolve().parent.parent
_SCRIPT: Final[Path] = _ROOT / "scripts" / "setup" / "setup-check.sh"
_BASE_TOOLS: Final[tuple[str, ...]] = ("git", "dirname", "basename", "head", "grep", "uname", "id")


def _tool(name: str) -> str:
    found = shutil.which(name)
    assert found is not None, f"missing host tool {name}"
    return found


def _run_in_repo(
    tmp_path: Path,
    *,
    files: dict[str, str],
    extra_bins: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[str]:
    repo = tmp_path / "repo"
    script_dir = repo / "scripts" / "setup"
    script_dir.mkdir(parents=True)
    script = script_dir / "setup-check.sh"
    _ = shutil.copy2(_SCRIPT, script)
    for rel, content in files.items():
        target = repo / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        _ = target.write_text(content, encoding="utf-8")

    git = _tool("git")
    _ = subprocess.run([git, "init", "-q", str(repo)], check=True)  # noqa: S603 - fixed git argv, no shell

    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    for name in _BASE_TOOLS:
        (bin_dir / name).symlink_to(_tool(name))

    bash = _tool("bash")
    for name, output in (extra_bins or {}).items():
        stub = bin_dir / name
        _ = stub.write_text(f"#!{bash}\necho {output}\n", encoding="utf-8")
        stub.chmod(0o700)

    home = tmp_path / "home"
    home.mkdir()
    return subprocess.run(  # noqa: S603 - script under test, no shell
        [bash, str(script)],
        cwd=repo,
        env={"PATH": str(bin_dir), "HOME": str(home)},
        capture_output=True,
        text=True,
        check=False,
    )


def test_ts_package_requires_node_and_pnpm(tmp_path: Path) -> None:
    result = _run_in_repo(tmp_path, files={"ts/package.json": "{}\n"})
    assert result.returncode == 1
    assert "MISS  node" in result.stdout
    assert "MISS  pnpm" in result.stdout


def test_ts_package_reports_ok_when_node_and_pnpm_exist(tmp_path: Path) -> None:
    result = _run_in_repo(
        tmp_path,
        files={"ts/package.json": "{}\n"},
        extra_bins={"node": "v22.0.0", "pnpm": "10.0.0"},
    )
    assert "ok    node" in result.stdout
    assert "ok    pnpm" in result.stdout


def test_repo_without_js_package_only_warns_for_node(tmp_path: Path) -> None:
    result = _run_in_repo(tmp_path, files={})
    assert "warn  node" in result.stdout
    assert "pnpm" not in result.stdout
