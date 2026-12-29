# CI builds

## Job sizing rule

Protect the slowest required chain of jobs. When sharing setup or reducing
runner queue time, measure the effect on that chain, including time spent
waiting for dependencies. Report the comparison on the pull request.

## Parallel CI layout

[CI](../../.github/workflows/ci.yml) separates source policy, Rust quality,
packaging and test jobs. Build jobs share binaries with test jobs through
artifacts. A cache hit can save compilation but cannot replace a test result.

For the x64 `linux-runtime-cli` and `linux-runtime-addon` artifacts, use
glibc 2.39 or newer (for example, Debian 13). The [audited CI build](https://github.com/jongleberry/no-mistakes/issues/10834)
references GLIBC_2.38 and weak GLIBC_2.39 symbols. Debian Bookworm (glibc
2.36) cannot load these artifacts. The published Linux packages target
glibc 2.35 or newer.

On pull requests, Linux Rust coverage builds separate library and integration
test archives. PR coverage, merge groups and the Rust backstop each split
integration tests across six shards. The PR shards produce coverage for the
[patch gate](#changed-line-coverage).
Merge groups run uninstrumented Rust tests on the combined change.
`Tests with coverage` checks the results against the selected jobs so a skipped
job only counts as success when the selection permits it.

The `rust-coverage-build` job defaults to four Cargo jobs on pull requests
and two on other events. Setting the `COVERAGE_CARGO_BUILD_JOBS` repository
variable overrides the default for every event. Before raising it, check the
build's `[resources] peak-lower-bound` output for memory headroom. Sampling
can miss short peaks.

When selected, Windows and macOS each run one native Rust job and
one real-addon API job. Linux API tests use a separate matrix. See the workflow
for the partitions and deadlines.

To check the matrix, compare the jobs in the [saved example](../../.github/scripts/fixtures/contributor-pages.json)
with their `strategy.matrix.include` entries in CI. Pass each example change
separately to `scopeOutput` in the [selector](../../.github/scripts/rust-pr-scope.mts)
to see which jobs a merge group needs.

## Internal Rust source pull requests

When every path matches `crates/<crate>/src/**/*.rs` (including files directly
under `src`), CI checks the direct owners before expanding reverse dependencies.
Changes to the core, CLI or N-API crate keep consumer checks. So do changes that
select the lockfile or Actions rules crates through any dependency, since
Linux API tests own their cross-runtime contracts. Unknown ownership and
mixed diffs keep the normal checks.

Other internal Rust source PRs skip JavaScript shards and their LCOV exports,
npm packaging, Linux API tests and shadow planning. Rust tests still cover
reverse dependencies. Linux runtime builds, AST analysis, Cargo package
verification and changed-line coverage still run. A downstream CLI or addon
output regression may first surface in the merge queue, where JS and Linux API
tests run. Cargo verification stays on the PR because the queue skips packaging.

## Rust input allowlist

The [Rust selector](../../.github/scripts/rust-pr-scope.mts) uses the
[input allowlist](../../.github/scripts/rust-input-scope.mts) on both pull
requests and merge groups. The queue compares its head with the queue base.
An unavailable diff selects all Rust and native jobs.

- `isRustInput` determines whether the change needs Rust validation.
  The [crate selector](../../.github/scripts/rust-crate-scope.mts) includes
  reverse dependencies so downstream tests can catch contract changes.
- `isNativeInput` selects Windows and macOS jobs independently of Linux.
  For example, a change to `crates/no-mistakes/src/lib.rs` selects Rust
  without native jobs. A change to `crates/no-mistakes-invocation/src/lib.rs`
  selects both.
- On pull requests, `validationScope` distinguishes compile inputs and CI
  scripts from test data and eligible [Markdown](#rust-markdown-inputs).

To add an input, add the path to `rust-input-scope.mts`, add the same path to
the `unscoped-input` regex in
[`no-unscoped-repository-input-read`](../../.ast-grep/rules/no-unscoped-repository-input-read.yml),
and add a case to `rust-pr-scope.test.mts`. `rust-input-scope.test.mts` compares
the rule with the allowlist for every tracked file, and `AST analysis` fails a Rust
source that reads a repository path outside the allowlist through `read_root`,
`repo_root().join`, a `CARGO_MANIFEST_DIR` join, or `include_str!`. Reads built from
non-literal paths and whole-repository loads (for example `load_v2_config` on the
repository root, which reads `.no-mistakes.yml`) are outside that rule: put such an
input under `fixtures/` or `test-cases/`, or list it by hand. The rule allows
`docs/` and the two plugin skill folders only for Markdown and the directory joins `docs/cli`, `docs/rules` and `docs/eslint-rules`, and rejects literals with an embedded `..` component.

## Rust Markdown inputs

Rust code and tests that read this repository's Markdown use `docs/`,
`plugins/no-mistakes/skills/`, `plugins/no-mistakes-rules/skills/github-actions-rules/`,
or `crates/`. Saved inputs under `fixtures/` and `test-cases/` also
trigger Rust validation. The [input list](../../.github/scripts/rust-markdown-inputs.txt)
is shared by the selector and the Rust docs test helper. The [AST rule](../../.ast-grep/rules/no-unscoped-repository-markdown-read.yml)
checks literal repository Markdown paths in Rust. Use Source policy and tooling
tests for assertions about other repository Markdown, including the root README.

On PRs the [Rust path selector](../../.github/scripts/rust-pr-scope.mts)
routes eligible Markdown under `docs/` and its generated whole-file skill
copies to `Docs tests` when these are the only Rust inputs. The manifest
[`scripts/skill-references.json`](../../scripts/skill-references.json) identifies
whole-file copies. Hand-written plugin references, partial copies, pages
read outside the docs suite and compile-time inputs keep full Rust tests.

The docs job runs the `docs_` modules of `suite_contracts`, including
executable rule examples. It replaces the usual Rust compilation checks,
documentation tests, crate tests and instrumented suites for that pull request.

## Cache capacity and cold-build validation

Only compare a cold build and a restored build with matching source,
toolchain, features and compiler settings. Use the `cold_cache` dispatch
input to measure a cold build. Record cache hits and the slowest required
job chain separately. A faster compile can still mean a longer queue wait.

### Cache budget

[Cache retention](../../.github/scripts/cache-retention.mts) removes obsolete
entries first. When over budget it can evict coverage workspace seeds from
open pull requests before eligible `main` caches. Other open PR entries and
unknown cache families stay protected. Within `main`, eviction rank takes
precedence over last access time. Check the script for the budget and eviction order. Protected
entries alone can exceed the budget.

### Cargo unit overlap profiling

Dispatch CI with `profile_native_compile` to measure a cold macOS runtime
build followed by test compilation in the same target directory. Compare
`cargo-units.json` reports for the same package, features, target and profile.
Check `fresh` to see whether Cargo actually reused a unit. Matching filenames
alone do not establish reuse.

## Release Rust resource budget

The [release workflow](../../.github/workflows/release.yml) limits concurrent
Rust compilation and splits LLVM work into more code generation units to
bound memory use even when compiling a single large crate. Compare peak
memory under the same runner limits. A cancelled build gives only a lower
bound. See [parallel validation](release.md#parallel-validation) for test
partitioning.

## Whole suites on main

Test CI warms caches on main. Each test workflow uses its own push paths
and concurrency group. A new JavaScript push cannot displace a waiting Rust
run unless it also selects Rust. When two matching pushes compete, the
newer run checks its entire suite on a tree containing both changes.
Running jobs finish. GitHub keeps the newest waiting run in each group.

The quality workflow scans the whole checkout for inline fixture writes and
raw paths. The repository check evaluates test correspondence against the
checked-in baseline, and the Node script validates its format. A replaced
push can therefore never become the starting point for a partial scan.
Pull requests and merge groups also compare baselines to their base commits
to catch growth.

The [Rust backstop](../../.github/workflows/rust-backstop.yml) runs the full
workspace on matching pushes to `main`. This can expose a missed dependency
after merge. Keep the PR and queue selectors accurate.

## Changed-line coverage

Test CI runs the [coverage-patch rule](../rules/coverage-patch.md) for pull
requests. It compares the synthetic merge commit that produced coverage with
its first parent, which a depth-two checkout includes. The source policy job
runs the coverage tooling tests in parallel with the instrumented build.
Merge-queue Rust tests run without instrumentation.

The `Rust tests and coverage` job checks changed lines in its
`Enforce patch coverage` step, which emits the CI annotations for uncovered
lines. It reads local Rust LCOV when Rust runs, avoiding another upload, runner
wait and checkout. JavaScript-only PRs run the same `Rust tests and coverage`
job and `Enforce patch coverage` step without Rust setup or report generation.

See the [gate configuration](../../.github/coverage-patch.yml) for the
thresholds and [local patch coverage](../../CONTRIBUTING.md#local-patch-coverage)
for reproducing a gap.

### Rust `cfg(not(coverage))` exclusions

Production Rust crates, including `no-mistakes-napi` and its `filesystem::tasks`
module, compile without `#[cfg(not(coverage))]` exclusions so instrumented
builds match the production surface and remain in `coverage-patch` and `crap`
scope. One test-only `#[cfg(not(coverage))]` gate remains:

- [`crates/no-mistakes/src/edge_index/tests.rs`](../../crates/no-mistakes/src/edge_index/tests.rs)
  (`direct_adjacency_constructor_and_invariant_cover_both_map_states`): a
  panicking generic constructor call causes LLVM to subtract downstream LCOV
  counters to zero, so `#[cfg(coverage)]` exercises
  `test_support::assert_adjacency_maps_are_consistent` directly while
  `#[cfg(not(coverage))]` retains the `EdgeIndex::from_adjacency_maps_by`
  panic contract test.

## Shadow test planning

Pull requests changing JS, TS or files under `packages/` run `shadow-test-plan` (`Shadow test planning`,
[`.github/scripts/shadow-test-plan.mts`](../../.github/scripts/shadow-test-plan.mts))
on `ubuntu-latest` after `changes` and `linux-runtime`. The job resolves the
checked-out synthetic merge commit (`HEAD`) and its first parent (`HEAD^1`) from
the depth-two checkout so the diff, dependency snapshots, and working tree match
the merge tree tested by CI, downloads `linux-runtime-cli`, and invokes
`no-mistakes impacted-checks` and `no-mistakes tests plan vitest` in shadow mode
without `pnpm install` (discovering the Vitest file inventory directly from
[`vitest.config.js`](../../vitest.config.js)).

The planner reports selections and fallback reasons in the `shadow-test-plan`
artifact. They do not change which tests run or block `tests-gate`.

## Checkout transfers

The workflow sets `GIT_HTTP_LOW_SPEED_LIMIT` and `GIT_HTTP_LOW_SPEED_TIME`
so checkout can retry a stalled connection before the step times out.

## Rust test bundle transfers

A stalled merge queue download can consume the entire job deadline. The
downloader suite uses real curl against a loopback server so it can distinguish
a stalled stream from a truncated response and verify that a retry starts
cleanly. A sandbox that denies local sockets prevents the server from starting
before curl can exercise any of those paths. The suite needs no GitHub access.
