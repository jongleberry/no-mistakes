# `crap`

CRAP (Change Risk Anti-Patterns) highlights functions with branching that tests
leave uncovered. The opt-in rule works for JavaScript, TypeScript, and Rust.
It combines McCabe cyclomatic complexity (`CC`) with the fraction of executable
LCOV lines hit inside the function span.

```text
score = CC² × (1 − coverage)³ + CC
```

A function with complexity 6 scores 42 with zero coverage, 10.5 with half
coverage, and 6 with full coverage. The rule compares the unrounded score.

```yaml
version: 2
rules:
  - rule: crap
    scope: repository
    include: ["src/**"]
    options:
      lcovFiles: ["coverage/lcov.info"]
      max: 30
      thresholds:
        - paths: ["src/payments/**"]
          max: 20
      baselineFile: .no-mistakes/crap-baseline.json
```

Pass repository-relative LCOV paths in `lcovFiles`. The rule merges shards
before scoring. A `DA` record counts as one executable line, and a positive hit
count marks it covered. Missing or unusable data follows the configured
`analysis.unanalyzable` policy. A function with no executable LCOV records has
unknown coverage. A function with zero hits has zero coverage.

Use `options.scope: { kind: project }` (the default) to score all selected files,
`{ kind: file, paths: ["src/file.ts"] }` to score selected files by exact
repository-relative path, or `{ kind: diff, base: origin/main }` to score
functions that intersect worktree changes since the merge base. Deletion-only
hunks use the preceding surviving line, or the first line at the start of a
file. Diff scope works from a repository or nested project root and scores
each selected function's full span.

Use positive integer ceilings for the default `max` (30), folder thresholds
(first match wins), and per-symbol entries in the shared version 1 baseline.
Inline `exceptions` use the same `file`, `symbol`, `max`, and optional `reason`
format. Use `countOptionalChaining: true` to count optional chaining as a
decision point, as with [complexity](complexity.md).

A function with complexity 6 and zero coverage exceeds the default ceiling.
Add tests for uncovered branches or split the control flow into simpler
functions. A fully exercised function with the same complexity passes.

The rule honors `no-mistakes-disable-file crap`, `no-mistakes-disable-line crap`,
and `no-mistakes-disable-next-line crap`. Place line suppressions on or directly
before the function declaration. The rule runs through `check` and async Node
`check()` and `analyzeProject()`.
