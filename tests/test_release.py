"""scripts/release/release.sh in a temporary repo, with stand-ins for release-check and the gate."""

import shutil
import subprocess
from pathlib import Path

import pytest

SCRIPT = Path(__file__).parents[1] / "scripts" / "release" / "release.sh"


def git(repo: Path, *args: str) -> str:
    identity = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "core.hooksPath=/dev/null"]
    done = subprocess.run(  # noqa: S603 - fixed git argv, no shell
        ["git", "-C", str(repo), *identity, *args],  # noqa: S607 - git from PATH
        check=True,
        capture_output=True,
        text=True,
    )
    return done.stdout.strip()


def commit(repo: Path, path: str) -> None:
    file = repo / path
    file.parent.mkdir(parents=True, exist_ok=True)
    _ = file.write_text(f"{path}\n")
    _ = git(repo, "add", "-A")
    _ = git(repo, "commit", "-q", "-m", path)


def release(repo: Path, version: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(  # noqa: S603 - the script under test, no shell
        ["scripts/release/release.sh", version],  # noqa: S607 - relative to the temporary repo
        cwd=repo,
        check=False,
        capture_output=True,
        text=True,
    )


@pytest.fixture
def repo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    # `git tag -a` needs an identity, and the developer's own git config must not matter.
    monkeypatch.setenv("GIT_CONFIG_GLOBAL", "/dev/null")
    monkeypatch.setenv("GIT_COMMITTER_NAME", "t")
    monkeypatch.setenv("GIT_COMMITTER_EMAIL", "t@example.com")
    _ = git(tmp_path, "init", "-q", "-b", "main")
    for name in ("scripts/release/check.sh", "scripts/quality/gate.sh"):
        stub = tmp_path / name
        stub.parent.mkdir(parents=True, exist_ok=True)
        _ = stub.write_text("#!/usr/bin/env bash\n")
        _ = stub.chmod(0o755)
    for name in ("release.sh", "gate_passed.sh"):
        _ = shutil.copy(SCRIPT.with_name(name), tmp_path / "scripts" / "release" / name)
    commit(tmp_path, "docs/changelog/README.md")
    return tmp_path


def test_changelog_directory_needs_an_entry(repo: Path) -> None:
    refused = release(repo, "0.1.0")
    assert refused.returncode == 1
    assert "docs/changelog/" in refused.stderr

    commit(repo, "docs/changelog/2026-01-01-first.md")
    assert release(repo, "0.1.0").returncode == 0
    assert git(repo, "tag", "--list") == "v0.1.0"


def test_changelog_entry_must_be_newer_than_the_last_tag(repo: Path) -> None:
    commit(repo, "docs/changelog/2026-01-01-first.md")
    assert release(repo, "0.1.0").returncode == 0

    commit(repo, "code.txt")
    refused = release(repo, "0.2.0")
    assert refused.returncode == 1
    assert "since v0.1.0" in refused.stderr

    commit(repo, "docs/changelog/2026-02-01-second.md")
    assert release(repo, "0.2.0").returncode == 0


def test_changelog_file_wins_and_needs_the_version_section(repo: Path) -> None:
    commit(repo, "docs/changelog/2026-01-01-first.md")
    commit(repo, "CHANGELOG.md")
    refused = release(repo, "0.1.0")
    assert refused.returncode == 1
    assert "## [0.1.0]" in refused.stderr
