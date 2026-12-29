Enable ESLint/Oxlint `no-mistakes/vitest-timeout-cap` with explicit test and
Vitest config/project `files` globs to cap defaults (`defaultMax`, `5000` ms)
and test/hook/suite overrides (`overrideMax`, `30000` ms). Same-module numeric
constants resolve; `unknownValues: "finding"` reports unresolved values.
See [plugin options](../docs/eslint-plugin.md#vitest-timeout-cap).
This file-specific capability uses the configured linter rather than a
repository catalog scan.

For `bun:test`, keep `setDefaultTimeout` calls (including imported aliases)
within `overrideMax`. When `requireReason` is on, a value above `defaultMax`
also needs an adjacent `// no-mistakes-timeout-reason: <explanation>` comment.
