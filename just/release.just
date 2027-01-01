# Releases: checks before tagging a version (scripts/release/). Practice: HQ practices/releases-and-versions.md.

# Check a release is ready: clean tree on main, tag (default v<version>) free and equal to the manifest version (Cargo.toml, package.json or pyproject.toml)
[group('release')]
[positional-arguments]
release-check *args:
    scripts/release/check.sh "$@"
