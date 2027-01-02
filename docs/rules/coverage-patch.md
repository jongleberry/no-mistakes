# `coverage-patch`

## Mixed LCOV reports

Bun can record zero hits for a function header even when Vitest V8
covers its body. With `lcovProviders`, the rule removes Bun zeroes on
whole JavaScript or TypeScript lines that cannot run separately, including
simple parameters and template continuations with only identifier substitutions.
A default parameter that calls a function or a conditional call inside a
template still counts. Other reports retain their own evidence. Without
the mapping, every report contributes its usual lines.

Header filtering covers plain, named-exported and default-exported function
declarations. Class methods, arrow functions and function expressions keep
their header misses. A mapping does not require additional reports.

By default (`lcovProviderMode: preserve-hits`), positive Bun hits are kept.
Set `lcovProviderMode: executable-lines` to exclude whole TypeScript or
JavaScript lines that hold only specifier re-exports (`export { x } from`,
`export * from`, `export * as ns from`, `export type` re-exports, and
type-only export declarations or aliases) from both hits and misses in Bun
reports. Mixed lines (such as `export { a } from './a'; start()`), local value
exports (`export { local }`), empty `export {} from './side-effect'`,
side-effect imports, comments, and strings keep their counts. Non-Bun reports
are unchanged. When `head` is set, this mode parses that Git revision's source
instead of the worktree; if the source cannot be read, decoded as UTF-8,
parsed, or has ambiguous line terminators (bare CR or Unicode line
separators), the report keeps its counts and the file is reported as
`unanalyzable`.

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

Reports are read only when the diff adds or modifies a line in a file the entry
selects, so a missing or empty report goes unnoticed until then. Set
`options.requireRecords` to catch a broken coverage producer on the next run
instead. It is off by default because some repositories write a placeholder
report on purpose when no coverage job ran.

Run `no-mistakes check --format json` from the repository root after collecting
coverage for the same checkout. The merge base of `options.base` and `options.head`
(defaulting to `HEAD`) defines the older tree. When `options.head` is omitted,
the current worktree supplies added and modified lines, including untracked
source files; when `options.head` is set, the rule diffs that commit's tree
against the merge base so uncommitted worktree edits do not enter the
changed-line diff (file discovery, disable directives, V8 shard
reconciliation, and executable-line checks still read from the current
checkout; `lcovProviderMode: executable-lines` reads committed source from
`head` for Bun reports). When Git detects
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
the [analysis policy](../configuration/rules.md); it defaults to `report`.

### Upgrading to pooled coverage

A suppression that was necessary with per-file thresholds can become unused
when a rule pools changed lines across files. At an 80% threshold, suppose
one file has a single uncovered line with a suppression and another has four
covered lines.

- Before pooling, the first file would score 0/1 without the suppression.
  The directive was needed and the check passed.
- With pooling, even counting the uncovered line gives 4/5 (80%). The
  directive no longer prevents a finding. If unused directives are errors,
  the check now fails with `unused-disable-directive`.

Delete the unused suppression. The five lines still meet the threshold.
A rule that retains per-file thresholds still needs coverage for that line
or a justified exception.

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

Compliant example: both changed executable lines have a positive hit count, even
if another unchanged line is uncovered.

Counterexample: a new return statement has zero hits, leaving one of two changed
instrumented lines covered. With `min: 90`, the finding points to that return
statement. To fix it, add a test that exercises it, then regenerate the LCOV reports.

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

For example, switching the uncovered line from a Swift `load(value: Int)`
overload to `load(value: String)` produces a new miss even if both bodies
contain the same statement. Moving that line down inside the original
overload preserves the allowance. The same distinction applies to C# generic
arity and event accessors, Python property roles, qualified Rust impl paths,
and anonymous JS or TS classes returned from different conditional branches.
Rust closure ordinals are omitted so inserting a covered closure does not move
existing debt. Any two Rust declarations in the same file that collapse to the
same normalized declaration scope — including same-named functions in sibling
closures, `#[cfg]`-gated same-named functions, or same-named local functions in
sibling blocks — report incomplete declaration analysis and block baseline
refresh instead of sharing one allowance. A uniquely named function nested
inside one of those parents keeps its own scope. Python
definitions include their enclosing if or match arm, so adding a fallback or changing
quote style leaves existing allowances intact.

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
([docs](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md#github-annotations)).

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

A row in `baselineFile` for a deleted file is reported the same way. Left in
place, it would excuse uncovered lines in the next file with that path. For
example, a row allows one uncovered line in `src/refund.ts`. The pull request that
deletes the file gets a finding at that row. Counterexample: a sparse checkout
leaves `src/refund.ts` out. Git still tracks it, so its row stays silent.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/coverage-patch.md).

<!-- cspell:ignore autoclosure -->
