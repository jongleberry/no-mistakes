# `coverage-patch`

## Why and when

Use this rule in pull request CI after the coverage producers have finished.
It catches untested edits even when overall repository coverage stays high.

## What it requires

By default, `options.aggregate: diff` checks `min` once per rule entry. Add the
covered line counts and divide by the total number of changed, instrumented
lines across the entry’s files. A file with no instrumented changes adds
nothing. The first matching entry owns each file.

For example, with `min: 80`, a fully covered four-line change and an uncovered
one-line change pass together (4/5). The same patch fails at `min: 81`.
Test the missed line and regenerate LCOV to reach 5/5. Set
`options.aggregate: file` to retain the previous behavior, where the
one-line change fails even at 80%.

The rule merges LCOV shards first, so a line covered in
any shard counts as covered once.

```yaml
rules:
  - rule: coverage-patch
    scope: repository
    include: ['src/**/*.ts']
    options:
      base: origin/main
      lcovFiles: ['coverage/**/lcov.info', '.tmp-lcov/*.info']
      min: 90
```

Run `no-mistakes check --format json` from the repository root after collecting
coverage for the same checkout. The merge base of `options.base` and `options.head`
(defaulting to `HEAD`) defines the older tree. When `options.head` is omitted,
the current worktree supplies added and modified lines, including untracked
source files; when `options.head` is set, the rule diffs that commit's tree
against the merge base so uncommitted worktree edits do not enter the
changed-line diff (file discovery, disable directives, V8 shard
reconciliation, and executable-line checks still read from the current
checkout). When Git detects
a rename, only edits in the renamed file count as changes. Deleted lines and changed lines without LCOV
line entries are outside the denominator. When a scoped changed file has no
LCOV record, the rule parses Rust (`.rs`), TypeScript/JavaScript
(`.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`, including
`.d.ts`), C# (`.cs`), and Swift (`.swift`) sources and reports the file as
unanalyzable only when at least one added or modified line falls inside an
executable construct (such as a function or method body, runtime statement,
initialized mutable field or stored property, computed/observer property body, or
runtime TypeScript `namespace` header) and contains non-comment, non-whitespace
code. Declaration-only changes outside executable bodies — such as Rust `mod`,
`use`, `type`, `struct`, `enum`, `union`, `extern`, trait signatures without
default bodies, attributes, and comments; TypeScript type/interface/ambient
declarations, type-only namespaces, and `.d.ts` files; C# `using`, namespaces,
`enum`, `delegate`, interface and abstract/extern method signatures,
auto-properties (`{ get; set; }`, `{ get; init; }`), uninitialized/`const`
fields, preprocessor directives, attributes, and comments; or Swift `import`,
type alias, `protocol`, `enum` cases, stored properties without initializers or
observers, `#if`/`#endif` directives, and comments — as well as comment-only and
blank lines inside multiline executable constructs (such as a multiline Rust,
C#, or Swift signature or body, or a multiline TypeScript runtime import) pass
without an LCOV record. Unreadable files, unparseable sources, and unsupported
extensions still report as unanalyzable.

llvm-cov maps nothing for the lazy initializer of a Swift global or `static`
stored property, so a file whose only code is such initializers can never have
a record, and it passes. A file still reports, as above, when it holds anything
llvm-cov may map: a function body, an instance property initializer, a closure,
`??`, `&&` or `||` (each compiles to an autoclosure), or an accessor or
observer. An enum associated-value default also still counts, and `main.swift`
always reports, because its globals run as top-level code. A call whose
parameter is `@autoclosure` cannot be seen from the calling file, so such an
initializer alone passes.

Configure `options.unanalyzable` using
the analysis policy; it defaults to `report`.

### Branch records

The rule judges `DA:` line hits only; `BRDA:` branch records never change a
verdict. The parser still accepts them the way the producing toolchain emits
them. `-` means not taken, and a negative count such as `BRDA:83,13,1,-51` (which
llvm-cov writes when a counter expression wraps) has no usable hit count, so it
records zero hits for that branch. It is not an error and does not make the
report unanalyzable. A `BRDA:` count that is not an integer or `-` still reports
a scoped malformed-line diagnostic.

### Vitest V8 shard reconciliation

When merging multiple LCOV shards for TypeScript or JavaScript files, Vitest's
`@vitest/coverage-v8` SSR transform can omit the `DA:` counter for a local
variable declaration initialized from a static imported-property chain (such as
`const maximum = LIMITS.pageSize`), while an import-only shard records `DA:L,0`.
If merged coverage records zero hits on that line and at least one other shard
for that file omitted `DA:L`, `coverage-patch` parses the file with `oxc` and
treats `L` as covered only when both conditions hold:

- Every declarator in the statement binds an identifier (without local
  shadowing) initialized with a non-optional static member chain rooted at a
  value `import` binding.
- An omitting shard recorded positive hits (`> 0`) on a strictly dominated
  following statement (or control-flow header) in the same statement list
  without crossing a prior branch or terminator.

Skipped branches, shadowed local bindings, optional chaining, and call
initializers stay uncovered.

A pool has one verdict. If it fails, each file with misses gets a finding
so annotations and `uncoveredLines` point to the right file. The first
message lists the entry by name or position, the pooled result and each
contributing file’s counts and missed lines. Later findings show the pooled
result and their own file’s counts. A single unnamed entry with only one
contributing file keeps the compact file message.

With `severity: advisory`, the baseline ratchet tracks each missed source
line together with its enclosing named declaration when available (for
TypeScript/JavaScript, Rust, C#, Swift, and Python). Adding covered lines
above a miss or inside the same declaration preserves its identity, while
moving a miss to an identical statement in another declaration fails as a new
site and a stale allowance. Existing count-based line allowances remain
readable and upgrade to declaration-scoped entries on the next
`--write-baseline` refresh.

Compare new and stale sites before refreshing an older declaration-scoped
baseline. Swift parameter types, C# generic arity and event names, Python
property roles, qualified Rust impl paths, and the surrounding if, conditional
or switch branch of anonymous JS/TS classes now contribute to identity.
Rust closure ordinals do not contribute because inserting a covered closure
would otherwise move existing debt. When two Rust declarations in the same file
collapse to the same normalized declaration scope — such as same-named
functions in sibling closures, `#[cfg]`-gated same-named functions, or
same-named local functions in sibling blocks — the affected misses report
incomplete declaration analysis and block baseline refresh instead of sharing
one allowance. A uniquely named function nested inside one of those parents
keeps its own scope.
Python getters retain the ordinary method name regardless of decorator
aliases. Setter and deleter declarations have distinct identities.
For Python declarations, the check includes
the enclosing `if`, `elif`, `else` or `match` arm and its guard when present.
An `if` or `elif` uses its own predicate, independent of preceding siblings.
These sites can change fingerprints on upgrade. Confirm each miss is the
same accepted debt before running `check --write-baseline`. Moving a miss
between overloads or accessors requires a separate decision.

In file mode each failing file produces one finding. Its `line` is the first uncovered changed
line, its `uncoveredLines` field lists every uncovered changed line in order,
and the default message names them as compact ranges:

```json
{
  "file": "src/main.ts",
  "line": 2,
  "message": "test lines 2-3, 7: 0/3 instrumented changed lines are covered; at least 100% required",
  "rule": "coverage-patch",
  "target": "uncovered-lines",
  "uncoveredLines": [2, 3, 7]
}
```

A custom `message` is shown before the breakdown for a multi-file pool and
before the default text for a single file. Both modes keep `uncoveredLines`.
Use `check --format github` to turn each finding into a GitHub Actions
annotation on its file and first uncovered line
(docs).

## Valid example

Add `src/total.ts` after the commit at `HEAD`. The report records hits on
both instrumented lines, so the patch meets the 90% threshold.

```yaml
# .no-mistakes.yml
rules:
  - rule: coverage-patch
    scope: repository
    include: ['src/**/*.ts']
    options:
      base: HEAD
      lcovFiles: [coverage.lcov]
      min: 90
```

```ts
// src/total.ts
export function total(amount: number) {
  return amount + 1;
}
```

```text
// coverage.lcov
SF:src/total.ts
DA:1,1
DA:2,1
end_of_record
```

## Counterexample

The same patch fails when the report shows zero hits on the return statement.
Only one of two lines is covered. Call `total` in a test and regenerate the report.

```yaml
# .no-mistakes.yml
rules:
  - rule: coverage-patch
    scope: repository
    include: ['src/**/*.ts']
    options:
      base: HEAD
      lcovFiles: [coverage.lcov]
      min: 90
```

```ts
// src/total.ts
export function total(amount: number) {
  return amount + 1;
}
```

```text
// coverage.lcov
SF:src/total.ts
DA:1,1
DA:2,0
end_of_record
```

## Options and defaults

The Git base, LCOV paths, and threshold have no defaults. The baseline and
exceptions default to no allowances.

- `base` is a Git revision available in the local checkout.
- `head` is an optional Git revision whose tree is compared against the merge
  base of `base` and `head`. When set, uncommitted worktree changes are
  excluded from the changed-line diff while source-dependent checks (file
  discovery, suppressions, V8 reconciliation, and missing-LCOV executable-line
  parsing) still read from the checked-out worktree, so run against the
  matching checkout (`lcovProviderMode: executable-lines` reads committed
  source from `head` for Bun reports); when omitted, `HEAD` selects the merge
  base and the current worktree supplies added and modified lines.
- `ignoreWhitespaceEol` is an optional boolean (default `false`) that excludes
  changes consisting only of trailing whitespace at the end of a line, matching
  `git diff --ignore-space-at-eol`. Leading indentation edits still count.
- `lcovFiles` names one or more repository-relative trace files or glob
  patterns (such as `coverage/**/lcov.info` or `.tmp-lcov/*.info`; `*` stays
  within a single path segment and `**` matches across directories, including
  hidden and gitignored paths). Absolute literal paths are also accepted
  for reports inside the repository. Existing exact file paths take precedence over
  glob expansion, overlapping matches are deduplicated before merging, and
  when the diff adds or modifies a line in a file the entry selects, missing
  literal reports or globs matching zero or only empty files fail the check.
  Otherwise the reports are not read, unless `requireRecords` is set. Malformed
  entries report as unanalyzable.
- `requireRecords` is an optional boolean (default `false`). Set it to `true`
  to fail an entry whose reports together hold no `SF:` record, whatever the
  diff; missing literal reports and globs matching zero or only empty files
  then fail too. Fix such a failure by checking that the coverage run succeeded
  and wrote to these paths. One empty report beside a report with records is
  fine, and a disabled entry or one that selects no file reads no report. Leave
  it off if a job writes a placeholder report (such as a lone `TN:` line) when
  it has nothing to measure.
- `min` is an integer percentage between 0 and 100 inclusive.
- `aggregate` defaults to `diff` (one pool per entry). Use `file` for a
  separate threshold check on each file.
- `baselineFile` and `exceptions` use the shared
  [baseline format](complexity.md). Each entry uses the symbol
  `uncovered-lines` and a `max` number of uncovered changed lines for its file.
  When a file stays within its cap, its missed lines leave the pool and
  covered lines still count. Tighten the cap as tests are added. An inline
  `exceptions` entry is used only when its allowance keeps a changed file
  within that cap. When the file has changed lines in the checked diff and
  complete evidence proves the entry suppressed no finding (the file has no
  missed lines, or more misses than the cap), the entry is unused and uses
  the shared `unused-allow-entry` diagnostic. Entries for files outside the
  checked diff, and invalid or incomplete LCOV evidence, defer that audit
  instead of guessing.
- An `exceptions` entry or a `baselineFile` row whose file was deleted is reported
  as `unused-allow-entry` at its own line, also when the diff adds no line. Delete
  the row, or correct its path if the file was renamed. A file that Git still
  tracks, for example in a sparse checkout or before you stage its deletion, is not
  deleted. A row for a file outside the entry's `include` is left alone, so several
  rule entries can share one baseline file. Other unused `baselineFile` rows are not
  reported. Set `reportUnusedAllowEntries: report` to fail the check on these rows.
- Deleted files are not judged in a copy that Git does not track, such as an
  unpacked archive. In a Git checkout, the baseline file is read on every run, and
  a missing or malformed one fails the check even when the diff adds no line. One
  exception: when a sparse checkout leaves out the baseline file itself and the
  diff adds no line, its rows are not judged and the check passes. A diff that adds
  a line needs the file.
- `stripPrefixes` is an optional list of path prefixes stripped from LCOV
  `SF:` records before matching changed files. Entries match in order:
  absolute prefixes strip before matching the repository root, and relative
  subpaths (such as `candidate-clients` for CI jobs that check out the PR into a
  subdirectory) strip after root or CI workspace stripping.

## Suppression

Suppress a finding with `no-mistakes-disable-next-line coverage-patch`,
`no-mistakes-disable-line coverage-patch`, or
`no-mistakes-disable-file coverage-patch` in the source language's comment syntax.
Suppression is per line. A line directive excuses only its own uncovered line: that line leaves
`uncoveredLines`, the message, and the `min` percentage (it counts as neither
covered nor uncovered; a directive on a covered line changes nothing). The rule checks the remaining
lines against `min` and anchors a failure on the first remaining miss.
`no-mistakes-disable-file` excuses all of the file's lines.

Node callers can use async `check()` or the check report from
`analyzeProject()` with the same YAML and LCOV files. The package exports
`CoveragePatchRuleOptions`, `LcovProvider`, `LcovProviders`, and
`LcovProviderMode`.

## Fix

Add a test that exercises the uncovered changed line, then regenerate the LCOV reports.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

[`crap`](crap.md) combines coverage with per-function complexity.

## Mixed LCOV providers

Add these options to each rule that reads the reports. Run
`no-mistakes check --root . --format json` after producing coverage.

```yaml
# Partial: under the rule's `options`
lcovFiles: [coverage/v8.info, coverage/bun.info]
lcovProviders:
  "coverage/v*.info": vitest-v8
  "coverage/bun.info": bun
lcovProviderMode: executable-lines
```

Use repository-relative globs matching selected reports. Correct unmatched
globs or add the missing report to `lcovFiles`. Give each report one provider.
When the patch adds no lines and skips reading reports, unmatched patterns
fail only if all report paths are literals. With a glob, the check defers
matching until it resolves the reports.
Omit the mapping to keep the original union. Under the default
`lcovProviderMode: preserve-hits`, only Bun zeroes on proven structural TS/JS
lines are removed and positive hits remain. Unmapped reports, default
expressions and conditional calls inside templates keep counting. For an
explicit `head`, the worktree cannot prove the committed source, so all lines
remain under `preserve-hits`.

Set `lcovProviderMode: executable-lines` to also exclude whole TS/JS lines
that contain only specifier re-exports (`export { x } from`, `export * from`,
`export * as ns from`, `export type` re-exports, and type-only export
declarations or aliases) from both hits and misses in Bun reports. Any other
value stops configuration loading with an error. Lines that also run code (such
as `export { a } from './a'; start()`), local value exports
(`export { local }` without `from`), empty `export {} from './side-effect'`,
side-effect imports, comments, strings, and non-Bun reports keep their counts.
When a changed set contains only excluded re-exports, no lines remain in the
denominator and the check passes. With an explicit `head`, this mode reads
and parses that Git revision's source instead of the worktree; if the source
cannot be read, decoded as UTF-8, parsed, or contains bare CR or Unicode line
separators, its counts stay as reported and the file is reported as
`unanalyzable`.

Header filtering covers plain, named-exported and default-exported function
declarations. Class methods, arrow functions and function expressions keep
their header misses. A mapping does not require additional reports.
