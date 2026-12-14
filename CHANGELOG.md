# Changelog

All notable changes to this library. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions: [SemVer](https://semver.org/) (breaking = major, minor while `0.x`).
Every major version carries a __Migration__ line: what a consumer changes to upgrade.

## [Unreleased]

## [0.1.0] - 2026-12-14

First release.

### Added

- `Route`, `Table`, `Method`, `Base`, `RouteError`: a named-route registry that builds percent-encoded paths and
  prefix/origin-joined links, no panics.
- A path that would hold a `.` or `..` segment is refused (`RouteError::DotSegment`).
- `ts/`: the TypeScript twin (`Table`, `Base`, `buildPath`, `createApiUrl`, `RouteError`).
- `scripts/quality/check_url_literals.py`: the URL-literal ratchet, configured by `url-literals.toml`.
- Dual license `MIT OR Apache-2.0`.

[Unreleased]: https://github.com/evocaslab/routes/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/evocaslab/routes/releases/tag/v0.1.0
