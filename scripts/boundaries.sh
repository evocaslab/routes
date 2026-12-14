#!/usr/bin/env bash
# Check the boundaries of ARCHITECTURE.md without a build.
#
# Usage: scripts/boundaries.sh
#
#   crate    Cargo.toml lists nothing under [dependencies]
#   package  ts/package.json has no "dependencies" and ts/src imports nothing
#
# One line per problem, then exit 1; prints "ok: ..." and exits 0 when clean. Run by `dossier check` (boundaries in
# dossier.yaml). No network, no build: text matching over the manifests and sources.
set -euo pipefail

cd "$(dirname "$0")/.."
problems=0

# The lines of the [dependencies] table that are not blank or comments.
listed="$(awk '/^\[/ { inside = ($0 == "[dependencies]"); next } inside && !/^[[:space:]]*(#|$)/' Cargo.toml)"
if [[ -n "${listed}" ]] || grep -qE '^\[dependencies\.' Cargo.toml; then
    echo "crate: Cargo.toml lists a dependency"
    problems=$((problems + 1))
fi
if grep -qE '"(dependencies|peerDependencies)"' ts/package.json; then
    echo "package: ts/package.json lists a runtime dependency"
    problems=$((problems + 1))
fi
if grep -rqE '^[[:space:]]*(import[[:space:]]|export[[:space:]].*[[:space:]]from[[:space:]])' ts/src; then
    echo "package: ts/src imports another module"
    problems=$((problems + 1))
fi

if [[ "${problems}" -gt 0 ]]; then
    echo "${problems} boundary problem(s)" >&2
    exit 1
fi
echo "ok: the crate and the TypeScript package depend on nothing"
