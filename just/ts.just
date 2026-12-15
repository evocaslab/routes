# The TypeScript package (ts/): its gate stages, run by `just q-check` (scripts/quality/gate-extra.sh).

# Install the package's dev dependencies from the lockfile
[group('ts')]
ts-install:
    pnpm --dir ts install --frozen-lockfile

# ESLint with typed rules, warnings are errors
[group('ts')]
ts-lint:
    pnpm --dir ts lint

# Type check (also proves the `@ts-expect-error` lines of the tests)
[group('ts')]
ts-typecheck:
    pnpm --dir ts typecheck

# Vitest, the shared fixtures included
[group('ts')]
ts-test:
    pnpm --dir ts test

# Known vulnerabilities in the lockfile (needs the network)
[group('ts')]
ts-audit:
    pnpm --dir ts audit

# Install, lint and type check: what a commit needs
[group('ts')]
ts-check: ts-install ts-lint ts-typecheck
