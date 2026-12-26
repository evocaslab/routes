# release-hosted-gate

## What changed

`just release` can take the green `check` run of exactly the released commit on `main` as its gate pass, instead of a
full gate on the releasing machine. It is off by default: `RELEASE_TRUST_HOSTED_GATE=on just release <version>`
(`scripts/release/gate_passed.sh`). A red, pending or missing run, another commit or uncommitted changes are no pass.
