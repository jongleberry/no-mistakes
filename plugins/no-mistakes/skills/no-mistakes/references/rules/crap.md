# `crap`

## Why and when

CRAP (Change Risk Anti-Patterns) highlights functions with branching that tests
leave uncovered. The opt-in rule works for JavaScript, TypeScript, Rust, C#, Swift, PHP, Ruby, Java, Kotlin, Go and Python.

Go and Python accept LCOV as well as Go cover profiles and coverage.py JSON.
Run coverage before checking. Go counters apply to block start lines with
statements. Go import paths use the nearest `go.mod`, including nested modules.
Any Go file in the repository inventory can make a profile record ambiguous,
even if `include` or the rule's scope excludes it. If a record matches multiple
files, coverage is unusable for the selected matches, even with
`unknownCoverage: complexity`.
When checking a subdirectory, an outer `go.mod` can confirm that a file
shares a nested module's profile key. A shared filename or directory suffix
alone does not invalidate a known match. To credit coverage directly, keep
the module manifest inside the checked root or supply local paths.
Python uses
`executed_lines` and `missing_lines`. Both use the same score and baseline.
Python functions and Ruby methods use the first statement of the body as
the start of the coverage span, even when it shares the declaration line.

Run coverage before `check`. When no report supplies usable executable lines,
the rule names the attempted `lcovFiles` paths once per rule application.
With no paths configured, it says so. The explicit `unknownCoverage: complexity`
fallback still works without configured paths or with a readable empty report.
It scores files without records by complexity and does not report a missing input.
If a shard is unreadable and
another is usable, each selected function still follows the unanalyzable policy.

## What it catches

The rule combines McCabe cyclomatic complexity (`CC`) with the fraction of
executable LCOV lines hit inside the function span.

```text
score = CC² × (1 − coverage)³ + CC
```

A function with complexity 6 scores 42 with zero coverage, 10.5 with half
coverage, and 6 with full coverage. The rule compares the unrounded score.

## Options and defaults

```yaml
version: 2
rules:
  - rule: crap
    scope: repository
    include: ["src/**"]
    options:
      lcovFiles: ["coverage/lcov.info"]
      max: 2
      thresholds:
        - paths: ["src/payments/**"]
          max: 20
```

Pass repository-relative report paths (for example `cover.out` from
`go test -coverprofile=cover.out ./...` and `coverage.json` from
`coverage json`) in `lcovFiles`. The rule merges shards
before scoring. A `DA` record counts as one executable line, and a positive hit
count marks it covered. Missing or unusable data follows the configured
`unanalyzable` policy, set at the top level or in the rule's `options`.
A function in a file with no LCOV record has
unknown coverage. Set `options.unknownCoverage: complexity` to score such a
function as fully covered instead, so its CRAP score equals its complexity and
it fails only when complexity alone exceeds its ceiling. The fallback applies
only when the merged LCOV has no record for the function's file: a recorded file
whose function span has no executable lines, and unusable LCOV, still follow the
policy, and an assumed score never marks a saved exception stale. The default,
`unanalyzable`, follows the policy above. A function with zero hits has zero coverage. When an LCOV
parse diagnostic has no source path, coverage is unusable for every function
selected by the rule.

Use `options.scope: { kind: project }` (the default) to score all selected files,
`{ kind: file, paths: ["src/file.ts"] }` to score selected files by exact
repository-relative path, or `{ kind: diff, base: origin/main }` to score
functions that intersect worktree changes since the merge base. Deletion-only
hunks use the preceding surviving line. A deletion before the first surviving
line selects no function. Diff scope works from a repository or nested project
root and scores each selected function's full span. A file-scope path that
matches no eligible source follows the rule's unanalyzable policy. The finding is
at the entry in the config file and names the path.

Each folder override needs `paths` and `max`. Share `ComplexityFolderThreshold[]`
with complexity for function limits only. CRAP rejects `fileMax`.

Use positive integer ceilings for the default `max` (30), folder thresholds
(first match wins), and per-symbol entries in the shared version 1 baseline.
Set `baselineFile` to a repository-relative path such as
`.crap-baseline.json`. An unreadable or invalid baseline produces a
finding on that file. Evaluation continues with the configured thresholds and
inline exceptions. The `exceptions` option uses the same `file`, `symbol`,
`max`, and optional `reason` format. `file` is a path and never a glob. Use `countOptionalChaining: true` to count
optional chaining as a decision point, as with [complexity](complexity.md).

A baseline `max` limits the CRAP score, which falls as coverage rises, so it does
not stop a covered function from growing more complex. A baseline file entry
(not an inline `exceptions` entry) may also set `maxComplexity`, a positive
complexity ceiling. A selected function fails when its complexity exceeds its
`maxComplexity`, whatever its coverage and CRAP limit, so an entry with `max` set
to the function's measured CRAP score (rounded up) and `maxComplexity` set to its
current complexity fails when coverage drops or complexity grows. Other rules' baselines reject `maxComplexity`. Keep the baseline file
outside `.no-mistakes/`, which only accepts config fragments. Closure symbols
such as `parse::closure#2` are numbered by position, so an entry for one can
move to a different closure when another is added before it (tracked in
issue 5805).
Project and file scopes
report baseline entries whose symbols disappeared from fully analyzed files.
A stale entry is reported at its line in the baseline file or the config file.
In project scope, a run over the whole repository also reports an entry whose
file was deleted. A file that Git still tracks, for example in a sparse checkout,
is not deleted.
In diff scope, Rust opaque-macro diagnostics follow their enclosing callable.
Macros with no known enclosing callable remain eligible for diagnostics.
In diff scope, the rule reports a shared baseline entry as stale only when
the diff selects every function with that key and each is within the threshold.

For PHP, use LCOV records for the `.php` source paths. The rule uses the
same callable names as [complexity](complexity.md). Coverage for an anonymous
function or property hook starts at its first body statement. For an arrow
body it starts at the expression. Creating a closure on an earlier line
does not cover its body. When creation and execution share a line, LCOV
cannot distinguish creating the closure from calling it.
An uncovered PHP function with two nested `if` statements scores 12.

For Ruby, provide LCOV records for the `.rb` source paths. A block or lambda
has its own score. Its decisions do not increase the enclosing method's
complexity.

For Java and Kotlin, use LCOV records with source paths such as
`SF:src/Pricing.java` or `SF:src/Pricing.kt` and line hits in the original
source. The rule uses the same scopes and decisions as
[`complexity`](complexity.md) and scores each lambda separately.

## Valid example

With the example ceiling of 2, this function passes when both executable lines are hit.

```ts
// src/delivery.ts
export function deliveryFee(express: boolean) {
  if (express) return 9;
  return 4;
}
```

```text
// coverage/lcov.info
SF:src/delivery.ts
DA:3,1
DA:4,1
end_of_record
```

## Counterexample

The same function scores 6 when neither executable line is hit.

```ts
// src/delivery.ts
export function deliveryFee(express: boolean) {
  if (express) return 9;
  return 4;
}
```

```text
// coverage/lcov.info
SF:src/delivery.ts
DA:3,0
DA:4,0
end_of_record
```

## Fix

Add tests for uncovered branches or split the control flow into simpler
functions.

## Suppression

The rule honors `no-mistakes-disable-file crap`, `no-mistakes-disable-line crap`,
and `no-mistakes-disable-next-line crap`. Place line suppressions on or directly
before the function declaration. A file directive also hides the stale baseline
entries of that file. The rule runs through `check` and async Node
`check()` and `analyzeProject()`.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

Use [`complexity`](complexity.md) for a branching limit without LCOV inputs.

## Mixed LCOV providers

Add these options to each rule that reads the reports. Run
`no-mistakes check --root . --format json` after producing coverage.

```yaml
# Partial: under the rule's `options`
lcovFiles: [coverage/v8.info, coverage/bun.info]
lcovProviders:
  "coverage/v*.info": vitest-v8
  "coverage/bun.info": bun
```

Use repository-relative globs matching selected reports. Correct unmatched
globs or add the missing report to `lcovFiles`. Give each report one provider.
Omit the mapping to keep the original union. Only Bun zeroes on proven
structural TS/JS lines are removed. Unmapped reports, default expressions
and conditional calls inside templates keep counting.

Header filtering covers plain, named-exported and default-exported function
declarations. Class methods, arrow functions and function expressions keep
their header misses. A mapping does not require additional reports.
