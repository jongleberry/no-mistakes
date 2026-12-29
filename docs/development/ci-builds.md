# Debug metadata in CI builds

## Job sizing rule

Protect CI's critical path. Combine jobs or steps when sharing setup
or reducing runner queue time saves time and the slowest required chain
stays the same length or gets shorter. Report the measured effect on that
chain.

[PR #3981](https://github.com/jongleberry/no-mistakes/pull/3981) illustrates the
boundary. Its first version ran formerly parallel shards in sequence on the
required path. The final change reverted that consolidation.

The `github-actions-authoring` skill's `references/job-sizing.md` defines the
pull-request targets of under 15 minutes wall time and under 30% setup per shard.

These consolidations shared setup or avoided runner queues while keeping the
slowest required chain intact (baseline 30-run non-cancelled PR medians:
15m04s non-Rust, 49m44s Rust):

- `Source policy and tooling tests` shares a depth-two checkout and pnpm setup
  with JavaScript policy and documentation links. The first parent scopes
  link checks. Those steps still skip cache warming pushes to main.
  JavaScript policy previously used 4 `ubuntu-slim` jobs at 52s
  median each (~38s checkout/pnpm setup for 2s–18s checks, plus 2m19s median
  wait each); combined into one `ubuntu-latest` job (1-vCPU `ubuntu-slim`
  runners timed out running `jscpd` over 5k+ files and `pnpm/setup` in runs
  `45876467292` and `45876841273`). Later steps use `if: ${{ !cancelled() }}`
  so formatting, lint, duplication, and spelling all report in one run.
- `cargo fmt --all -- --check`: previously a separate `ubuntu-latest` matrix
  entry in `quality-rust` (13s check, 26s total, 9m04s median wait); folded as
  a post-Clippy `if: ${{ !cancelled() }}` step in `all-feature Clippy` (2m26s
  - 13s = ~2m39s, well below the 5m57s sibling `PostgreSQL source identities`
    matrix entry).
- `retain-caches` performs a single repository-wide sweep after the main-push
  producers finish. The seven equivalent calls in run `46045845814` each
  took 17–25 seconds, with 82–88% spent before the retention script started.
  The sweep stays off the required checks' critical path.

JavaScript shards upload their own LCOV reports on pull requests. The final
Rust coverage job downloads those shard reports and concatenates them for the
changed-line coverage gate, whose LCOV parser already merges repeated file
records across coverage inputs. This avoids a separate merge job's checkout,
Node setup, dependency installation, and blob artifact transfer without moving
that setup onto the required chain.

Parallel test shards (`javascript-shards`, `linux-api-tests`,
`rust-coverage-shards`) remain parallel.

## Parallel CI layout and measured baseline

The pull-request workflow splits compilation-heavy checks into producer and
consumer jobs, with matrix shards for independent test work. This section
describes the current layout and labels the measured baseline and intermediate
heads explicitly. The original parallelization timings are recorded in
[PR #3322](https://github.com/jongleberry/no-mistakes/pull/3322).

The current validation graph is organized as follows:

- Source policy/tooling tests, Rust quality checks, JavaScript policy checks,
  and documentation link checks run independently. Rust quality shares a dependency cache
  across two jobs. One runs all-feature and default-feature Clippy, checks tests
  without default features and checks formatting. The other runs PostgreSQL
  source identities, release Clippy and coverage warnings. Both run in the
  merge queue. In [PR #7008](https://github.com/jongleberry/no-mistakes/pull/7008) (run `49421607867`)
  their compiler and test steps totaled 310 and 330 seconds respectively.
  JavaScript formatting, lint,
  duplication, and spelling checks run sequentially in one `ubuntu-latest` job
  so they share one checkout and `pnpm install`.
- Cargo release tools install through the shared local
  [`install-cargo-tools`](../../.github/actions/install-cargo-tools/action.yml)
  action. It downloads the exact release asset directly, verifies its pinned
  SHA-256, and retries only transient transfer failures inside the caller's
  existing step deadline. Direct download was chosen over an actions/cache
  restore because the successful path is already one small release download;
  a cache probe would add network work without shortening CI's critical path.
- JavaScript test shards use `ubuntu-latest`: the Oxlint plugin allocator
  aborts on `ubuntu-slim` in this suite, matching the
  [upstream allocator issue](https://github.com/oxc-project/oxc/issues/20331).
  Lightweight policy, report, and aggregate jobs use the slim image where their
  tooling supports it.
- Superseded pull-request runs stop the validation gates and the Rust
  coverage merge when GitHub cancels the workflow. Active runs still evaluate
  dependency results and reject failures.
- The Linux runtime job builds the CLI and N-API addon in one Cargo invocation
  and uploads separate binaries for the AST check and Linux real-addon tests.
  Built separately, the two differ only in the main crate's `default` feature
  name, which still makes Cargo compile that crate twice. The `default` feature
  holds only `mermaid-validation`, which both builds already enable. Ordinary JavaScript tests run in two parallel Vitest
  shards. On pull requests only, each shard uploads its LCOV report for
  changed-line coverage, and the final Rust coverage job concatenates those
  shard reports. Merge-queue, dispatch, and non-main push runs run the shards
  with coverage disabled. Linux real-addon cases run in two isolated matrix
  jobs, using the shared case partitioning script even for tests registered
  through umbrella imports.
- PR Rust coverage archives the changed Cargo packages and their transitive
  reverse dependencies. Changes that select `no-mistakes` split library and
  integration targets across parallel producers. A smaller closure uses a
  single archive with all its test targets.
  The library archive feeds three weighted shards. In
  run 49736666941 ([#7561](https://github.com/jongleberry/no-mistakes/pull/7561))
  the two library shards took 239 and 242 seconds and finished last because
  their build finished later. A third shard divides that work further.
  Combined archives keep two shards (`rust-coverage-shards`), and
  the integration archive feeds four independent shards
  (`rust-coverage-shards-integration`).
  Both producers allow two minutes for upload including finalization. On failure
  a three-minute replacement upload overwrites any finalized copy and supplies
  the new ID and digest. This keeps the five-minute bound and preserves debug data.
  Each PR shard downloads its producer’s artifact by ID and verifies its SHA-256
  digest before extraction. A first attempt lasting 120 seconds or below 512 KiB/s for 15 seconds triggers
  one fresh attempt within the shared 285-second budget. This uses the same
  downloader as the merge queue and keeps the two builds independent.
  The integration shards start as soon as integration compilation finishes
  instead of waiting for the library build. Every shard runs its archive's full
  test suite.
  CI runs every test in the selected crates, because test planning never
  narrowed this repository.
  Planning in CI is worth trying again when the planner can bound what each file
  read can open, or when many crates have no file reader in their dependencies
  ([#8560](https://github.com/jongleberry/no-mistakes/issues/8560)).
  Split archives use the Nextest case times of at least two seconds in the
  [timing fixture](../../.github/scripts/fixtures/rust-coverage-timings.json):
  the slower of the two attempts of pull-request run 51212860732. The one set of
  weights also balances merge-queue shards: instrumented cases are slower, but
  the slow ones stay slow relative to each other. A case's time also depends on
  what runs beside it: `call_site_assembly_check_json_snapshot` took about 80
  seconds beside light cases and over 200 beside heavy ones, so one sample can
  badly understate a weight.
  Combined archives keep hash partitioning. Their first shard checks timing keys
  against the Nextest inventory for the selected packages or the whole workspace.
  A stale key fails the run so a renamed test cannot silently lose its weight.
  For split archives, each shard checks its own inventory and the planner assigns the
  largest estimates first to the currently lightest shard. Unlisted cases use
  a group default. The PR report job extracts both archives concurrently into
  separate directories. It checks test IDs and shared paths before assembling
  the report tree. Only the per-archive Nextest binary inventory may differ.
  Once Cargo merges the raw profiles, both LCOV exports read the merged profile
  concurrently. The supplemental export retains the test and CLI objects and
  its source filter for `crates/no-mistakes/src/tests/`.
  To refresh the fixture, use
  `gh run view <run-id> --job <shard-job-id> --log` for all shards and
  record every passing case of at least two seconds per group in milliseconds,
  keyed by Nextest binary ID and test name, and set `sourceRun` to the run. Use
  all shards of one run, and each case's slower time when the run has more than
  one attempt. The report checks
  each shard against its own archive, combines the two binary inventories, and
  exports patch LCOV from both groups. Documentation tests run independently with their own ordinary Cargo
  cache, so they cannot rebuild an uninstrumented library on the coverage
  producer before shards start. The collector checks complete execution and
  stages the downloaded raw profiles under shard-specific names. It hard-links
  the read-only profiles when the download and report directories share a
  filesystem and copies them across filesystems. Reporting uses those profiles
  to produce LCOV for the patch gate after complete test execution.
- Coverage reporting and coverage checks run only on pull requests. The Rust
  coverage shards, the `Rust tests and coverage` report, the integration
  producer, and the JavaScript LCOV upload steps carry pull-request-only
  conditions. Merge-queue runs, pushes,
  dispatches, and `release.yml` collect no coverage (release runs
  `pnpm run test:ci --coverage.enabled=false`). Every other event runs the
  uninstrumented Rust tests through build-once producers
  (`rust-tests-merge-group-build` and `rust-tests-merge-group-build-integration`)
  and their weighted shard matrices (`rust-tests-merge-group` and
  `rust-tests-merge-group-integration`), and `tests-gate` requires those jobs
  everywhere except on pull requests, where it requires `Rust tests and coverage`. The one non-PR coverage
  producer is `Build instrumented Rust tests`, kept only to populate caches that
  PR builds restore (pushes to main, a dispatch with `seed_coverage_cache`) and
  to measure cold and warm builds (`ci/cold-build`, `ci/warm-build-*`). A warm
  dispatch no longer requires or consumes the `rust-coverage-build` archive:
  only pull requests download it. It produces no shard, profile, or LCOV.
  [`coverage-patch-workflow.test.mts`](../../.github/scripts/coverage-patch-workflow.test.mts)
  locks these conditions.
- Library unit tests must not depend on a built CLI. The former standalone
  library jobs (see [Retired standalone library jobs](#retired-standalone-library-jobs))
  no longer run; an ast-grep rule and the default-feature Clippy entry keep
  that invariant.
- On `push` and `workflow_dispatch`, `macos` and `windows`
  use the full [Rust path allowlist selector](../../.github/scripts/rust-pr-scope.mts)
  (`rust`). On `pull_request` and `merge_group`, `macos` and `windows` narrow to `native`
  (`isNativeInput` in [rust-input-scope.mts](../../.github/scripts/rust-input-scope.mts)),
  which covers the platform/invocation and N-API crates, native fixtures and JS
  suites, platform packaging, Cargo/toolchain/build scripts, and native
  CI/release wiring (#5818). Non-platform Rust crates, non-native fixtures, and
  docs skip macOS and Windows jobs on PRs and in the queue. Non-platform Rust inputs
  keep Linux Rust coverage on PRs unless the only Rust inputs are
  [eligible Markdown pages or their whole-file copies](#rust-markdown-inputs).
  Those PRs run only the docs contracts on the Rust side. Docs-only PRs
  outside `FULL_TEST_PREFIXES` and `FULL_TEST_FILES` also skip Linux runtime
  builds, JavaScript shards, and package checks. Main pushes select native
  jobs for any Rust change. Pull requests compare against their merge
  base. Main uses workflow path filters for entire suites and keeps Test CI
  cache-only. Manual dispatches have no diff base. Missing or empty
  diffs select all outputs (`rust=true`, `native=true`). Renames contribute
  both old and new paths.
- Each native Rust lane builds only `no-mistakes-invocation`. Windows publishes
  an archive for one test runner. macOS builds and runs the harness on the
  same runner and also runs the macOS build-diagnostics unit tests off the
  native API critical path. Both native API lanes build and test on one runner
  and run one shard. Each uses the platform CLI and addon to exercise the
  platform-specific compiled API suite (addon loading, CJS/ESM async parity,
  filesystem freshness, path normalization, cross-process and worker locks,
  atomic rename, invocation diagnostics, worker progress handling, and the
  download-integrity CLI parity regression). Linux `linux-api-tests` runs the
  complete compiled API and rule suite across two shards.
  The same jobs run a real CLI fixture and the `cli_smoke` harness with
  `NO_MISTAKES_CLI_BIN`. macOS retains Git filesystem monitor cleanup, Git timeout JSON,
  and blocked configuration tests. Windows retains a drive-qualified check
  with a deadline, and the small Job Object harness exercises CRLF and UTF-16
  console behavior. Linux coverage retains the portable CLI cases. Windows
  fork PRs skip the Defender exclusion step.
- `Tests with coverage` aggregates native and JavaScript component
  jobs. It accepts native skips when their path output is false and rejects
  failures or unexplained skips. The two macOS jobs retain per-run concurrency
  slots on PRs and dispatch, and per-job supersession slots on main. The
  existing main-push allowance for a cancelled macOS job still applies. The
  native producers publish archives for validated exact-commit reuse. Release
  uses its own workflow and does not consume these scope outputs.

Native API consumers use the [runtime downloader](../../.github/scripts/download-native-runtime.py)
instead of a JavaScript artifact action so completed transfers do not depend on
an action process draining its event loop. Platform jobs select their exact
target artifact; Linux supplies its CLI and addon names in one invocation so
both components share one deadline. Each artifact comes from the validated
producer run and is verified against its SHA256 metadata. The downloader closes
network, archive, and temporary-file resources before returning.
Artifact metadata requests and transfers retry transient connection failures (timeouts included),
byte-progress stalls, and HTTP 429 and 5xx responses up to `DOWNLOAD_ATTEMPTS` with exponential backoff inside the shared
`OVERALL_SECONDS` deadline (defined in
[download-native-runtime.py](../../.github/scripts/download-native-runtime.py)).
The Python supervisor polls the output file and kills an attempt after
`STALL_SECONDS` without new bytes. A slow attempt has no separate wall-clock cap:
it may continue while bytes arrive, with the shared overall deadline as the backstop.
Retries before a range rejection use `--continue-at -`, so a degraded stream aborts and
resumes from the partial bytes on a fresh connection instead of consuming the full budget
on attempt one. Range rejections (`RANGE_UNSUPPORTED` or HTTP 416 with partial bytes)
first verify whether the bytes on disk already form the complete artifact. Otherwise they
preserve the partial archive as a `.partial` file, report why resume is impossible, and
restart fresh once. Those fresh retries do not use `--continue-at -`; before each one
starts, the downloader removes bytes left by the previous fresh attempt so file-size
progress is measured against the replacement stream rather than the discarded stream.
Other HTTP 4xx responses and digest mismatches fail immediately. The downloader reports
metadata, transfer, checksum, extraction, and total timings—plus active artifact,
attempt count, and partial bytes on failure—to distinguish network stalls from completion
stalls. Its internal deadline leaves room before the workflow step deadline; an exhausted
transfer still fails the required native API gate.

Coverage reports pass every archived test executable explicitly to LLVM. Cargo's
new output layout uses metadata markers to distinguish test binaries from build
script outputs; the archive omits those markers. An implicit directory scan can
therefore report only the CLI and lose valid unit-test mappings. The explicit
object inventory feeds LCOV exports. Single-archive PR runs merge profiles and
export directly from the inventory because Cargo's scan can find no executable
with enough metadata in the archive. Split runs also export the supplemental
report for the production tests command.

Build producers restore registry sources and compiler/Rust-source-keyed workspace
caches. Compatible Linux development checks also share a dependency cache.
Native and coverage producers avoid a second compiled-dependency
cache: their full workspace snapshots already contain those artifacts. The workspace cache contains both Cargo
artifacts and a manifest of tracked input content hashes. After preparing the
runtime crate types, a helper restores old timestamps only for unchanged input
bytes and keeps changed or new files fresh. Cargo still checks compiler,
configuration, feature, and dependency fingerprints normally. The manifest is
captured only after a successful build and saved with that build's artifacts;
never restore it independently.

The Linux runtime job discards the workspace profile, Rust
metadata, and compiler input manifest when a restore fails or returns no
matched key. The cache action can report an extraction error as a miss.
This means an ordinary miss can also cost a dependency rebuild, but Cargo
never builds over a partial extraction from that restore. Exact and prefix
matches retain their artifacts. Only successful steps with a primary key can seed a new
cache after a miss or prefix match. An exact hit needs no new entry.

In macOS pull-request smoke CI, the runtime build replays timestamps when its
workspace cache restores an exact or prefix match. When the runtime cache
misses, Cargo builds from the fresh timestamp left by rewriting the runtime
manifest. The `no-mistakes-invocation` tests compile afterwards and need no
timestamp replay of their own.

Workspace restores require the same compiler and Rust flags. The first fallback
key also requires the same Cargo configuration, so only tracked Rust source bytes
may differ. After a manifest, dependency, profile, or package-version change, the
coverage workspace starts empty. The native, Linux runtime, and merge-queue
workspaces have a second fallback that reuses the previous generation, and prune
its obsolete hashed outputs before the next snapshot. The v2 namespace resets the accumulated v1 payloads. Cargo
still checks dependency, feature, and profile fingerprints normally. This makes
unchanged native and archived Rust test artifacts reusable across fresh checkouts
without hiding source changes. Dependency caches remain reusable when Rust source
changes. A cold or changed native library still requires compilation. Rust target
caches are saved on main, and a manual dispatch with `seed_coverage_cache` can
publish a coverage cache. Pull requests restore target caches. Only the coverage
integration producer can also save a seed on a complete cache miss. Other
multi-job pipelines share their newly built outputs through artifacts, while
fresh Windows and macOS Native API PR builds use their binaries directly on the
build runner and skip `Upload native-runtime`.

On pull requests, main pushes, and manual runs, Rust coverage prefers the exact
source key, falls back to a trimmed v3 archive with the same runner platform,
full compiler identity, Rust flags, manifests, lockfile, compiler wrapper and
archive driver. Both producers restore independently. Only unchanged files
verified against the saved input hashes regain their old timestamps. Cargo
checks the selected units' features, profiles and dependencies. A failed
restore or rejected manifest discards the target before compilation.

After uploading a freshly built archive, the integration producer can seed
the PR's isolated cache. The restore step must succeed, return a primary key
and match no entry. Forced cold builds and reused archives skip the save.
The producer removes test and profile executables before saving.
Later runs on that PR can reuse the same dependencies
in both producers without adding a dependency between the jobs. A source
fallback never triggers another save. The first cold run still compiles
both selections independently and pays the seed upload cost.

The library producer removes test executables from the workspace archive before
saving it on main or during an explicit seed dispatch. It can restore the
instrumented `no-mistakes` test executable separately on a verified exact
workspace hit.
That cache key includes the workspace input manifest's digest. Main and explicit
seed runs can fill a missing executable cache when the checkout matches the
exact restored manifest. Cargo validates fingerprints when Nextest archives the
tests. The integration producer and cross-source restores use the workspace
cache alone for compiled artifacts.

Both instrumented producers use `coverage-rustc.sh`, which serializes only the
`no_mistakes` crate compile to stay inside runner memory. The integration
producer uses `CARGO_BUILD_JOBS=2`. The library/all-targets producer
(`rust-coverage-build`) reads its job count from the repository variable
`COVERAGE_CARGO_BUILD_JOBS`:

- Unset (default): 4 on `pull_request`, 2 on `merge_group`, `push`, and manual
  runs. A PR-only trial of 4 jobs means an out-of-memory failure hurts only that
  PR's run.
- Set: the value overrides every event, including the merge queue, as soon as the
  next run starts. Set it with
  `gh variable set COVERAGE_CARGO_BUILD_JOBS --body 4 -R jongleberry/no-mistakes`
  and clear it with `gh variable delete COVERAGE_CARGO_BUILD_JOBS -R jongleberry/no-mistakes`.
- Runners have 4 vCPU and 16 GB RAM, and the instrumented `no_mistakes` rustc
  peaks near 9.4 GB (an estimate from earlier observation with no recorded run;
  `with-resource-samples.sh` replaces it with a measured figure). Raise the variable only after the peak-memory numbers are in:
  `with-resource-samples.sh` prints
  `[resources] peak-lower-bound peak_used_mib=... peak_top_rss_mib=...` at the end of
  the build step and writes it to the job summary. The figure is a lower bound: it
  is the maximum of 15-second samples, so a shorter spike can exceed it. On
  2026-11-30, the `Build instrumented Rust tests` job on merge-queue runs took
  14m19s with 1 job
  (run 46502258059)
  and 9m00s and 7m44s with 2 jobs
  (runs 46506008009 and 46507363337; measured in [#5082](https://github.com/jongleberry/no-mistakes/pull/5082)).

The coverage build keeps default debug info and default `codegen-units` for
dependency crates (preserving warm `coverage-workspace-v3` fingerprints), while
setting `profile.dev.package.no-mistakes-core.codegen-units=64` and
`profile.test.package.no-mistakes-core.codegen-units=64` in
[`.github/scripts/rust-coverage-shards.mts`](../../.github/scripts/rust-coverage-shards.mts).
PR coverage gates (`coverage-patch` in the `Enforce patch coverage` step of
`Rust tests and coverage`, and CRAP) consume line coverage
(`DA:` / `LF` / `LH`), which stayed invariant across CGUs in LCOV parity checks
even though per-CGU generic instantiations can add function-coverage entries. Raising
`no-mistakes` CGUs from 16 to 64 reduced warm `.rs`-change `Build instrumented
Rust tests (lib)` from 428 s (`47509248846`) to 316 s (`47585258080`, `4m 00s`
Cargo, `peak_used_mib=9609`, `peak_top_rss_mib=8772`) and total PR wall time
from 757 s to 638 s. A `256`-CGU comparison was slower in both warm
(`47582265843`: 407 s lib build, 705 s total) and cold (`47583639736`: 494 s
lib build) runs, while `CGU=64` with `COLD_BUILD=true` (bypassing both target
and Cargo registry caches) completed `Build instrumented Rust tests (lib)` in
451 s (`47586512711`, `7m 04s` Cargo, `peak_used_mib=9557`, vs `peak_used_mib=11374`
at `CGU=16` in `47515120112` with registry cache warm).

The Linux Clippy, release-warning and coverage-warning rows restore dependency
targets across three minimal flag/profile cache families (`494.93 MiB` /
`0.483 GiB` total) and save only on `main`: `linux-runtime-v1` with
`NM_CI_RUST_CACHE_PROFILE=clippy-check` (`170.59 MiB`, saved by `all-feature Clippy`
and shared read-only by `default-feature Clippy`), `rust-quality-release-check-v1`
with `NM_CI_RUST_CACHE_PROFILE=clippy-check` (`153.89 MiB`, saved by
`release warnings` for `target/release/deps`), and `linux-runtime-v1` with
`RUSTFLAGS="-D warnings --cfg coverage"` (`170.44 MiB`, saved by
`coverage warnings`). Comparing cold baseline run `47569485072` against warm
run `47578765020`: `all-feature Clippy` moved from `151s` (`135s` check; `120`
compiled, `206` checked) to `154s` (`123s` check; `7` workspace compiled, `7`
checked, `0` external), `default-feature Clippy` moved from `173s` (`153s`
check; `112` compiled, `194` checked) to `168s` (`141s` check; `21` compiled
with `15` external, `71` checked with `64` external, due to default-feature vs
`--all-features` unification), `release warnings` moved from `185s` (`172s`
check; `117` compiled, `187` checked) to `137s` (`112s` check; `7` workspace
compiled, `7` checked, `0` external), and `coverage warnings` moved from `166s`
(`155s` check; `120` compiled, `206` checked) to `117s` (`98s` check; `7`
workspace compiled, `7` checked, `0` external). Retention keeps `rust-quality-release-check-v1` and `rust-quality-validation-v1`
as active families (pruning only superseded entries) and continues aging out unused
`linux-runtime-v1` variants after two days without access. In the consolidated
`quality-rust` matrix, the `validation` row restores and saves its own
`rust-quality-validation-v1` dependency cache (`NM_CI_RUST_CACHE_PROFILE=validation`)
across its release-warning, coverage-warning, and PostgreSQL source identity steps,
and builds the `PostgreSQL source identities` slice with `CARGO_BUILD_JOBS=4`. The Clippy row (including `no-default test check`) keeps the shared `linux-runtime-v1` snapshot that the Linux runtime,
packages, N-API and merge-queue Rust test jobs restore. The source policy job
scans tracked binaries before setting up pnpm and keeps running in parallel
with Rust compilation.

## Internal Rust source pull requests

When every path matches `crates/<crate>/src/**/*.rs` (including files directly
under `src`), CI checks the direct owners before expanding reverse dependencies.
Changes to the CLI or N-API crate keep consumer checks. So do changes that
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

The [allowlist](../../.github/scripts/rust-input-scope.mts) names the repository
paths that Rust, coverage and native jobs read. Clippy uses its compile-input subset
(`isRustSourceInput`), so a documentation or script change never selects a lint run.
Pull requests also gate native macOS and Windows jobs on `isNativeInput` in
[rust-input-scope.mts](../../.github/scripts/rust-input-scope.mts) (`rust`
remains the full Rust allowlist, and non-PR events keep running native jobs for
all Rust inputs).

| Input | Paths |
| --- | --- |
| Rust sources and builds | `crates/`, `*.rs`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain(.toml)`, `clippy.toml`, `.cargo/` (at any depth), `.config/` (nextest) |
| Saved inputs | `fixtures/` and `test-cases/`, except `test-cases/eslint-snippets/` outside paths with AST-derived Rust owners |
| Markdown | Only the folders in the [input list](../../.github/scripts/rust-markdown-inputs.txt) |
| Self-checks | `.no-mistakes.yml` |
| Node bindings | `packages/no-mistakes/`, `tests/js/` (the Linux native API tests and the shared Vitest setup), the `packages/no-mistakes-*` platform packages, and the eslint plugin registry (`src/index.js`, `src/index.d.ts`) |
| CI | `.github/workflows/ci.yml` and `release.yml`, `.github/actions/`, `.github/coverage-patch.yml`, `.crap-baseline.json`, `.complexity-baseline.json`, and the cargo, coverage, native, nextest, rust and related scripts (not their `.test.` files) |

JavaScript dependency and Vitest configuration files (`package.json`,
`pnpm-lock.yaml`, `pnpm-workspace.yaml`, and `vitest.config.js`) are outside
this allowlist and are validated instead by the ungated Linux JS, package, and
N-API jobs (`javascript-shards`, `quality-source`, `packages`, `linux-runtime`,
`linux-api-tests`, and `ast-analysis`).

Other paths skip Rust validation on pull requests and merge groups. The
merge queue compares its head with the queue base. An unavailable diff
selects all Rust and native jobs.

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

The docs lane runs the `docs_` modules of `suite_contracts`, including
`docs_coverage` and executable rule examples. It replaces Rust documentation tests, Rust
crate and N-API crate tests, both instrumented builds, their shards and the
Rust coverage report. The required gate rejects a skipped docs lane.
Rust quality, including PostgreSQL source identities, runs for source inputs
and Rust-visible CI changes. The independent docs-only selector still governs
JavaScript and runtime checks, so a bundled plugin copy retains those checks.

Pushes and merge groups do not apply this docs override. On PRs and merge groups the native
macOS and Windows suites run when `isNativeInput` matches. Unavailable or
empty diffs run full validation.
The `Tests with coverage` and `AST analysis` required gates accept intentional
skips, including docs-only pull requests (`needs.changes.outputs.docs-only ==
'true'`), which skip Linux runtime builds, JavaScript shards, and package checks
while still running documentation links, source policy, and JavaScript policy
(cspell). Merge-queue runs and pushes to `main` keep the full suite.

When Rust validation runs, the [crate selector](../../.github/scripts/rust-crate-scope.mts)
maps changed paths and AST-derived crate-owned fixtures (from [rust-path-owners.mts](../../.github/scripts/rust-path-owners.mts)) onto Cargo workspace members,
expands transitive reverse dependencies from the Cargo manifests, and gates
both `napi-tests` and the per-crate steps inside `crate-tests` (`Rust crate tests`,
which restores the shared `linux-runtime-v1` dependency cache and runs the
selected non-NAPI suites—`ts-facts`, `rule-kernel`, `invocation`, `coverage`,
`lockfile`, `complexity`, `actions-rules`, `postgres`, `queues-rules`,
`playwright`, `impacted-checks`, `workflow-topology`, `tsconfig-gate`,
`testing-rules`, and `dynamodb`—bottom-up in the workspace dependency graph) on their crates being selected.

`crate-tests` is a two-leg matrix, because its sequential steps ran almost as
long as the whole merge-queue run. `analysis` runs the TS facts and PostgreSQL
steps and `rules` runs the rest. Each step keeps its own `cargo test -p`
command: Cargo resolves third-party features for the packages in one command,
so combining commands would change what each crate is tested with and could hide
a missing feature. For the same reason the restored cache, built for the CLI and
addon, supplies only part of the dependencies; the others are compiled with
different features. The PostgreSQL
step runs `no-mistakes-ts-analysis` alongside `no-mistakes-postgres-sql`,
`no-mistakes-postgres-engine`, and `no-mistakes-postgres-rules` to share
compilation of their common dependencies. The `docs-tests` execution step
likewise passes `needs.changes.outputs.rust-coverage-packages` as
`COVERAGE_PACKAGES` to `rust-validation.sh doc`, which delegates to
`rust-package-args.mts --doc` to run documentation tests only for the selected crates with
documentation-test-enabled library targets (while `push` runs on `refs/heads/main` keep
running `rust-validation.sh doc-build` over `--workspace` so the shared
documentation-test cache stays warm for every crate, and `release.yml` runs
`rust-validation.sh doc` without `COVERAGE_PACKAGES` over `--workspace`).
Workspace-level inputs, shared
fixtures, unmapped paths, and manifest read failures fail open to running every
crate suite, workspace documentation tests, and a full PR archive, while `tests-gate` accepts a skipped `napi-tests` or `crate-tests` job only when `RUST_REQUIRED` or all relevant selection outputs are explicitly `false` (ignoring `ACTIONS_RULES_REQUIRED` on `merge_group`). Pushes to `ci/cold-build` and
`ci/warm-build-*` select every Rust job so both measurements run the same
test scope, including repeat pushes with a previous successful diff base.
Snapshot reference auditing uses the executed packages and AST-derived
cross-crate insta snapshot owners; crate-owned fixture mappings select
test scope without making every saved `.snap` a Rust snapshot. Release
validation audits the whole workspace.

## Cache capacity and cold-build validation

The issue #3330 audit found 35 cache records totaling 10.526 GiB, above the
repository's default 10 GB allocation. Main held 5.485 GiB and pull-request refs
held 5.041 GiB. Full workspace targets overlapped dependency-only caches, and
compatible quality jobs maintained separate dependency snapshots. This can evict
an otherwise valid key: the #3329 coverage key restored at 09:45 UTC and missed
at 10:02 UTC. The audit supports eviction as a cause; it does not establish the
reason for every miss.

Five caches from the merged #3329 were deleted (2.502 GiB). Concurrent main
writes meant the subsequent live inventory was 34 records totaling 9.552 GiB,
not a subtraction from the earlier snapshot. Open-PR caches were preserved.
Compatible Linux development jobs now share a dependency family; release,
documentation, compiler, architecture, and platform boundaries remain separate.
Six duplicate compiled-dependency layers are retired. Their producers instead
share source-only registry caches per platform, including system-crate source
timestamps needed to avoid unnecessary build-script recompilation. Registry
contents are independent of compiler flags; compiled artifacts remain isolated
in their workspace families. Workspace crates are excluded from the remaining
dependency-only caches. Each producer uploads its build archive once for its
test consumers. On a complete coverage workspace miss, a seed saved by the
integration producer on a PR is scoped to that PR for subsequent builds.
pnpm store snapshots save on main only. The
action may still write its separate small lockfile-verification records.

The cache-retention workflow removes closed-PR caches (both
`refs/pull/<n>/(merge|head)` and merge-queue
`refs/heads/gh-readonly-queue/main/pr-<n>-<sha>` refs), retired workspace
versions, and superseded main snapshots of known families (including
`codeql-overlay-base-database-*` per language, `v1-rust-release-*` release
dependency caches, and `pnpm-lockfile-verified-*` records). `oven-sh/setup-bun`
runs with `no-cache: true` in `ci.yml` and `javascript-main.yml` so PR and
merge-queue runs do not write duplicate Bun caches. Exact-compatible pnpm snapshots share all three content hashes;
retention keeps the largest complete store, then deduplicates populated stores
per platform, architecture, and Node runtime so superseded lockfile generations
do not crowd out workspace snapshots. Different platforms, architectures, Node
runtimes, and unknown key formats remain separate.

Two best-effort jobs apply repository-wide retention on a main push.
`retain-caches-linux` starts when the Linux runtime and merge-queue producers
finish. It does not wait for the coverage producer, usually the slowest: main run
`51627494906` had saved every other workspace by 16:54:30 UTC, but its old copies
stayed until the coverage build finished at 16:59:17. A sweep deletes an old copy
only when a newer one of the same family is in GitHub's cache list, so a failed
save keeps the old one. `retain-caches`
runs after all producers finish, if at least one published build outputs or
succeeded. Cleanup also runs
when a same-repository PR closes, using the retention script from `main`, and
when a main-push run of Test CI or Benchmarks finishes. GitHub starts no
`pull_request` run for a PR closed with merge conflicts, and a run Dependabot
triggers gets a read-only token, so the job skips Dependabot closures; the next
main-push cleanup prunes both. A run can save caches before a
later job fails, so cleanup also runs after unsuccessful completions.

After deduplication it removes a coverage library executable that does not
belong to the newest coverage workspace, or whose workspace is evicted in the
same plan ([#5489](https://github.com/jongleberry/no-mistakes/issues/5489)).
While the inventory exceeds 8 GiB, cleanup then evicts open PR coverage
seeds (least recently accessed first), followed by main workspace snapshots.
macOS and Windows native jobs run on pull requests and in the merge queue, so
no platform goes first. Eviction puts CodeQL overlay base databases (`codeql-overlay-base-database-*`)
first before any Rust workspace, then follows queue minutes saved per GiB held,
lowest first: Linux runtime workspaces (`linux-runtime-workspace-v2-*`; cold Linux producers still finish before
the coverage and native chains), then Windows native caches, then macOS native
caches, and the coverage workspace, coverage executable, and merge-queue
workspace (`merge-queue-workspace-v2-*`) last;
least recently accessed first within each rank. A cold macOS or Windows producer
costs 15m versus 3m and 9m versus 2.5m (runs `43389713210` and `43393167734`).
Other open PR records, unknown
families, release dependencies, and active benchmark handoffs also remain
protected. If protected entries alone exceed the budget, cleanup reports the
remaining excess. Individual uploads can briefly precede their cleanup jobs,
so the policy does not reserve quota atomically.

A later main release repopulated the inventory to 10.480 GiB. Retiring its nine
accumulated v1 workspaces and ten duplicate pnpm snapshots projects to 2.704 GiB
before fresh v2 workspaces and source-only registry caches. This is a transition
projection, not a steady-state size claim: the 8 GiB retention limit bounds
subsequent workspace growth. Active benchmark source runs retain their exact
handoffs until their consumers finish.
Pagination and PR lookups are bounded; incomplete inventories fail rather than
claiming headroom. Cleanup uses trusted workflow code and metadata only, never
PR code with write permissions.

Merge-queue run `47496138450` ([#5775](https://github.com/jongleberry/no-mistakes/pull/5775))
took 13.5 minutes instead of about 8 because `Build standalone library tests (1/3)`
missed every restore prefix and compiled for 9m10s. The shard 2 and 3 builds
took 1m11s and 37s on warm caches. Retention runs from 2026-12-04 and
2026-12-05 held the main inventory at 7.4-7.9 GiB with 21-25 families. The
09:15 UTC run on 2026-12-04 measured 8.196 GiB and evicted one workspace by
access order alone (0.631 GiB, the size of the Linux runtime CLI snapshot,
which was re-saved on 2026-12-05). The 06:43 UTC run measured 15.198 GiB during
a generation overlap and evicted three workspaces. No retention report in that
window lists the shard 1 snapshot as deleted, so it was evicted between runs.
Access-order eviction with no family priority could remove any critical-path
snapshot.

### Cache budget

GitHub gives the repository 10 GB (10^9 bytes). Retention evicts workspace
snapshots above 8 GiB (8.59 GB). The planned total after cleanup is 6.9 GB, from
sizes measured on 2026-12-24 ([#8843](https://github.com/jongleberry/no-mistakes/issues/8843)):

| Cache on `main` | Budget | Largest measured | A hit saves |
| --- | ---: | ---: | --- |
| macOS native runtime | 1.09 GB | 1.09 GB | about 3.3 min (4 misses timed) |
| Windows native runtime | 0.93 GB | 1.08 GB | 2.4 min |
| Linux runtime | 0.81 GB | 2.05 GB | 1.1 min |
| Coverage workspace and executable | 0.67 GB | 0.67 GB | 1.2-2.6 min |
| Merge queue | 0.61 GB | 3.03 GB | about 5-8 min (3 misses timed) |
| Ten Rust dependency and registry caches | 2.24 GB | 2.24 GB | not measured |
| pnpm, Bun and tools | 0.53 GB | 0.53 GB | not measured |

The Linux and merge-queue budgets are the sizes of a snapshot built without an
older one. Their second restore key omits the manifest hash, so a manifest merge
restores the previous generation, and saving old and new units together made them
grow: Linux went from 0.81 GB to 1.20 GB and 1.72 GB over two such merges.
Restoring a merge-queue snapshot of about 3 GB took 100-113 s longer in both
queue build jobs. Both jobs now drop the units that their own build did not use,
as the native jobs do. A failed prune warns and saves the larger snapshot.

The Consumer check has no workspace cache. It hit in 28 of 67 runs, saved about
3.6 minutes in an advisory job, and took 0.6 GB. It keeps its dependency cache.

The total can pass the budget while `main` saves, because an old generation stays
until a sweep finds its replacement. If the Linux, merge-queue, Windows and macOS
snapshots are all saved before the first sweep, the calculated peak is about
10.3 GB, or more when a lockfile change also replaces dependency caches. Deleting
each old copy inside the job that saved the new one would lower that peak, but
those jobs also build pull requests and would need `actions: write`.

If the total gets too high again, the Linux runtime cache is the next one to
remove: it saves the least.

Cold macOS run `43404256731` spent at least 884.77 seconds compiling the root
library before cancellation of its first test target. Dependency crates were
fresh. Its symbol-free, unoptimized, build with incremental compilation disabled used the default 16
code-generation units. CI now uses 64 units for the root package's development
and test profiles on macOS, including runtime builds and archived tests.
Dependencies retain their settings; features, assertions, selected targets, and
test execution remain unchanged. `CARGO_INCREMENTAL=0` is explicit for both cold
and restored builds, including jobs that bypass the cache action. This is a compile-parallelism experiment whose
hosted timings must establish the benefit, not a timeout increase. Bounded
Darwin memory, process, and thread probes accompany slow-build diagnostics.

For controlled measurement, dispatch CI with `cold_cache=true` to bypass Rust
target restores. After that run succeeds, dispatch the exact same commit with
`reuse_build_run=<cold run ID>`. If the dispatch trigger is not yet available on
the default branch, push that commit to `ci/cold-build`, followed after success
by `ci/warm-build-<cold run ID>`. These explicit measurement refs run the full
validation graph without optional benchmarks and without coverage shards. Ordinary PR behavior is unchanged.

Warm validation retains Rust and LLVM tool installation for the profile-pooling
self-test, even when compilation is skipped. The warm path validates the
completed source run's repository, workflow, event,
and exact commit, then requires all eight unexpired build archives before
downloading them. It reuses compiled
binaries, not test results: every test runs again, and coverage profiles are
collected and merged anew. That experiment used the project floors and CRAP gate
in effect at the time. A normal
PR cannot request cross-run reuse. Report warm artifact reuse separately from
ordinary target-cache restoration, and include queue, setup, transfer, and
aggregate time in end-to-end measurements. Never rerun jobs to obtain a better
sample.

### Cargo unit overlap profiling

Native build diagnostics include `cargo-units.json` for runtime compilation and
each selected test target. The report preserves Cargo's package ID, target and
crate types, resolved features, complete reported profile, freshness, and
logical output paths. Context records the command, compiler, environment, and
runner metadata. Cargo JSON is collected from stdout independently of verbose
stderr, and the diagnostic log is flushed before final report capture. Matching
filenames or reported unit descriptors do not establish fingerprint compatibility;
`fresh=true` is Cargo's evidence that a unit was reused in that invocation.
Comparisons report the normal root library separately from package-wide counts,
which also include the build script, CLI, and test harnesses. The experiment
requires the expected runtime library/CLI and each selected test harness before
accepting a successful phase as evidence; empty or incomplete reports fail.

For a controlled shared-target experiment, dispatch the existing workflow with
`profile_native_compile=true` and `cold_cache=true`:

```sh
gh workflow run ci.yml --ref <branch> -f cold_cache=true -f profile_native_compile=true
```

The extra macOS job restores no cache or build artifact. Its driver requires the
workspace's default `target` directory because the archive uses `target/debug`;
external or nested target directories fail before compilation. Use a fresh
checkout for cold profiling. An existing Cargo debug tree or compiler-info file
also fails before mutating anything. It
builds the original runtime configuration first, restores the original
library-only manifest bytes, then builds the unchanged selected test archive in
the same target directory. It never copies fingerprints or forces Cargo to
accept an artifact. Original manifest restoration and partial diagnostic reports
also cover failing runtime/test commands. The experiment has a 25-minute step
and 30-minute job bound for both sequential build phases and report upload;
normal producer deadlines remain unchanged.

The artifact `native-compile-profile-aarch64-apple-darwin` contains phase wall
times, all Cargo unit reports, runtime-versus-test comparisons, successive-target
comparisons, and the original logs/timing reports. The ordinary producers,
shards and required checks stayed the same in the measured revision.
The extra job is an explicit profiling experiment, not a replacement producer
or an ordinary PR dependency. Compare complete runs, including queue and
transfer time, before adopting a graph change.

The runtime and test graphs differ even with the same root features and profile
overrides. Runtime emits Rust and shared libraries; tests use a Rust library and dev-dependencies
that enable additional dependency features. A test-first local experiment also
showed a runtime root rebuild after those dependency differences. Do not publish
a test-produced runtime as equivalent or merge the producers merely because
some dependencies are fresh. The hosted evidence and decision are recorded in
the PR for #3333.

The preliminary Linux experiment used Rust 1.100.0, six Cargo jobs, 64 root
code-generation units, no incremental compilation, and the original N-API and
warning settings. Its selected test-first build compiled 325 units in 99.84s
(root library 72.39s). The following runtime build reused 278 units but compiled
nine in 78.17s, including the root library again for 74.10s. These are different
commands on Linux, not a macOS speedup comparison. The observed dependency
feature differences were:

| Dependency       | Runtime features               | Additional test graph features |
| ---------------- | ------------------------------ | ------------------------------ |
| `bstr`           | `alloc`, `std`                 | `default`, `unicode`           |
| `nix`            | `default`, `process`, `signal` | `time`                         |
| `regex-automata` | Existing runtime feature set   | `dfa-search`                   |

The root library's own default features and reported profile matched, but its
dependency closure did not. Retaining the independent production graph avoids
substituting a wider dependency feature graph without measuring compatibility.

### Controlled Rust-cache-cold measurement

Run `43422140537` at `fae9ed847` disabled every Rust target and registry
restore. Both native macOS Cargo reports recorded zero fresh units, so
dependencies were rebuilt too.
The test precompile step completed in 8m30s and the CLI/N-API build in 11m18s,
within their unchanged 15-minute bounds. The root library dominated each build:
334.4 seconds in the test producer and 537 seconds in the runtime producer.
These are one controlled cold observation, not a tail-latency guarantee.

The complete run took **17m01s**. The macOS test producer finished at +10m11s;
its longest Rust shard took 6m29s and finished at +16m44s. Independently, the
coverage producer finished at +7m45s, its longest shard at +12m13s, and the
collector at +13m57s. The cold ten-minute target remains unmet even with the
cache-capacity correction: compilation and subsequent test execution still
exceed that budget. Splitting the small native harness compilation alone cannot
remove the root-library cost.

The merged cold report covered 338,683/342,109 lines (99.00%),
39,060/39,331 functions (99.31%), and 344,756/351,672 regions (98.03%). All 98%
floors, CRAP, and complexity gates passed.

The final paired measurements at `060a9edb9` both passed every gate.
Rust-cache-cold run `43435782830` took 24m10s including macOS scheduling delays.
Its test precompile and runtime build steps took 10m46s and 9m10s. The macOS
Rust producer finished at +14m37s; its second shard waited until +20m11s and
finished at +23m52s. Warm artifact-reuse run `43439705900` took 6m50s,
rerunning every test with fresh coverage profiles. This demonstrates
successful cold completion and a warm path under ten minutes; the cold target
still needs compilation and scheduling reductions. The final cache-generation
and retention changes affect cache publication/restoration, not these compiler
or test commands. Real-addon provenance cases register effects/export parity, checks,
and mixed-demand unions separately. Each union still recomputes all standalone
reports and compares the complete CJS/ESM prepared results; negative entries
remain covered. The unchanged 5,000 ms per-test gate measures each behavior
without bundling all export-parity queries into that same case.

The partitioned Rust suite uses an `exec` runner to preserve the existing argument-sensitive
fetch CLI test. That one exact case receives its ordinary Cargo filter arguments
without the additional exact-match and output-capture flags; every other case
and argument is
passed through. The test stays in its partition, shares the same coverage
profile environment, and retains its exit status and signals. This avoids both
skipping the case and adding a Node process before every Rust test.

The baseline is completed workflow run `43349743109`, collected before this
parallel layout. Its reported end-to-end PR wall time was
28m15s. The completed job intervals in that run show the longest jobs and the
work that dominated them:

| Baseline job               | Wall time | Dominant measured steps                                                                                                      |
| -------------------------- | --------: | ---------------------------------------------------------------------------------------------------------------------------- |
| Native tests (macOS ARM64) |    26m57s | CLI/addon build 10m09s; Rust test precompile 7m31s; platform Rust tests 3m35s; API tests 3m17s                               |
| Native tests (Windows x64) |    26m19s | CLI/addon build 4m31s; Rust test precompile 4m53s; platform Rust tests 7m08s; API tests 5m49s                                |
| Rust tests and coverage    |    18m43s | Instrumented test build 5m28s; test execution 12m01s                                                                         |
| Lint and source checks     |    12m48s | Compiler lint runs 1m39s and 1m34s; release check 1m26s; no-default test check 1m29s; PostgreSQL source identity tests 3m36s |
| JavaScript tests           |    11m00s | Native build 4m26s; ordinary tests 3m09s; real-addon API tests 2m22s                                                         |
| Standalone library tests   |     9m58s | Library test command 9m10s, including compilation and test execution                                                         |

The macOS runtime build's library unit took 472.9 seconds; the first test
precompile command rebuilt that unit in 372.2 seconds. The root features,
crate types, and stripped debug settings matched, but test dependencies changed
the dependency feature graph: the [byte string library](https://crates.io/crates/bstr)
added `default` and `unicode`,
`regex-automata` added `dfa-search`, and `nix` added `time`. Those changes
propagated through dependency fingerprints to the root library. A normal runtime
build therefore did not eliminate test compilation. The current producers build
and cache their respective graphs independently and run concurrently; each test
archive is then reused by all its consumers without another Cargo build.

These were one completed run, not a tail estimate. The macOS native Rust-cache
restore missed, and its separately keyed native test-artifact cache also
missed. The run therefore records a cold native build path; it does not prove
that every future run will be cold or warm. The timings include runner setup
and, for each job, its own cleanup. The earlier macOS native path alone exceeded
the ten-minute target. The following completed parallel measurements distinguish
cache states and include scheduling overhead.

### Test shard sizing

Keep setup below 30% of each test shard's wall time, measured from job start
to the start of the test step. The wall-time denominator includes test execution,
reporting, and cleanup. Queue time is separate. Main run
`46045845814` ([#4764](https://github.com/jongleberry/no-mistakes/pull/4764))
spent a combined 422 seconds running the Windows Rust shards, 336 seconds running
the Windows API shards, and 184 seconds running the Linux N-API shards. Dividing
the Linux N-API test time evenly across two runners projects a setup share of
23% (28 / 120 seconds) at
the maximum observed setup times. Windows API uses one shard because one of two
measured shards spent 47 of 150 seconds on setup. With the full 336-second
baseline API test time, the maximum observed setup projects to 18%
(73 / 409 seconds). JavaScript projects
27% (24 / 89 seconds, using 130 seconds of combined test execution). Use observed per-shard timings to check the balance.

The full macOS Rust job caches Cargo dependencies and rebuilds its workspace
harnesses. Main runs `46020851639` and `46038889294` both downloaded a 4.62 GiB
workspace snapshot and reached the step deadline during extraction. The required
build and tests then skipped, so they had no case inventory to upload. The
dependency-only cache is best effort. Inventory upload runs after the test step
starts, including when tests fail. Node.js setup and the native build diagnostic
tests run after the Rust inventory upload, so a setup retry cannot block the
Rust archive or test steps. Coverage shards overwrite their diagnostic artifact
if GitHub Actions reruns the shard in the same workflow run.

### Native Rust test selection

The Windows and macOS archive builders select `no-mistakes-invocation` and
archive the test executables with their case inventory and checksums.
The Windows Job Object and console tests keep serial execution. Each platform
runs one deterministic partition. The archive validates the commit and
checkout path before running, then retains the case inventory and outcomes.

Linux's Rust integration coverage runs the full CLI PostgreSQL and package
configuration snapshot suites. It also retains the real blocked-check worker.
The native watchdog uses a FIFO directly, and both workers run the same
handshake, timeout, exit-code, phase, and elapsed-time assertions. Native smoke
uses the built executable for CLI-specific tests that need platform behavior.

Main run `46045845814` ([#4764](https://github.com/jongleberry/no-mistakes/pull/4764))
spent 457 seconds in Windows Rust precompile and 440 seconds in macOS Rust
precompile. Those samples include the full CLI and snapshot harnesses. They are
recorded in the [native timing baseline](../../.github/scripts/native-rust-costs.json).

### Completed parallel validation

Parallel validation run `43385163008` completed successfully at `1bf45eee1`,
before the macOS shard-count adjustment.
It took **26m58s** from workflow creation to the last completed job. Selected
job intervals include setup, artifact transfer, and cleanup:

| Parallel job                                | Execution time |
| ------------------------------------------- | -------------: |
| Linux CLI / addon producers                 |  4m20s / 3m23s |
| AST analysis                                |            28s |
| Linux real-addon tests                      |          2m25s |
| Instrumented Rust producer                  |          8m34s |
| Slowest Rust coverage shard                 |          3m58s |
| Merged Rust coverage and gates              |          1m40s |
| Standalone library producer / slowest shard |  5m20s / 1m38s |
| Native runtime producer, macOS / Windows    |  7m49s / 9m00s |
| Native Rust producer, macOS / Windows       | 16m10s / 9m54s |
| Slowest native Rust shard, macOS / Windows  |  4m20s / 4m28s |
| Slowest native API shard, macOS / Windows   |  1m55s / 2m25s |

Merged Rust coverage was 98.0325% regions (344691/351609), 98.9977% lines
(338596/342024), and 99.3110% functions (39059/39330); the unchanged CRAP gate
passed. Every required check passed. This is one completed sample, not a tail
estimate or evidence that the ten-minute target has been reached.

The macOS Rust producer missed a compatible workspace-cache prefix and compiled
its first target in 12m19s. Its previous snapshot had been saved successfully in
run `43378356388`, but was absent from the repository cache inventory before
this run finished. The inventory contained roughly 12.7 GB of active caches at
inspection. A cache key cannot guarantee retention under repository-wide cache
pressure. Subsequent macOS Rust shards waited as long as 7m57s before starting;
in the previous completed run, API shards waited 8m23s to 12m02s. The adjusted
macOS matrices use three Rust shards (rebalanced from two after 306–381s shard
1/2 runs left insufficient headroom under the 9-minute deadline) and two API
shards to reduce repeated setup and runner contention, while Windows retains
six.

A later completed run `43389713210` at `56c7d9064` passed in **19m49s** with
70 passing checks. Its macOS Rust producer restored a compatible workspace
snapshot: all four Cargo commands reused their targets, taking 5.59 seconds
combined, and the producer completed in 3m08s including setup and artifact
handling. Linux CLI/addon producers took 56/60 seconds. The macOS runtime
producer missed every workspace fallback and compiled for 11m52s, taking
14m49s overall. Coverage and standalone producers
also missed workspace caches and took 8m42s and 7m22s overall.

That run exposed a separate matrix dependency delay: macOS Rust consumers
waited 6m17s for the Windows producer, while Windows API consumers waited
9m00s for the macOS runtime producer. Native pipelines now use independent
producer and consumer jobs per platform. Each platform can start its tests as
soon as its own artifacts are ready; the aggregate still requires every job.
The split removes that dependency delay while preserving the cold-compilation
bound and cache retention limits.

The independent-platform layout completed successfully in warm-cache run
`43393167734` at `b17e05d2d`, with 70 passing checks and three optional skips.
End-to-end wall time was **10m45s**. The workflow was created at 08:25:56 UTC,
but its first job started at 08:27:04 UTC, a **1m08s scheduling interval**.
From first job start to the final aggregate, elapsed time was **9m37s**. That
sample therefore exceeded the end-to-end target despite an execution path
below ten minutes.

| Warm-cache job                                      |        Execution time |
| --------------------------------------------------- | --------------------: |
| Linux CLI / addon producers                         |         1m00s / 1m07s |
| Instrumented Rust producer / slowest shard / report | 1m26s / 3m47s / 1m44s |
| Standalone library producer                         |                 1m06s |
| Native runtime producer, macOS / Windows            |         2m41s / 2m30s |
| Native Rust producer, macOS / Windows               |         2m58s / 2m13s |
| Slowest native Rust shard, macOS / Windows          |         6m03s / 4m16s |
| Slowest native API shard, macOS / Windows           |         3m09s / 2m17s |

The macOS runtime Cargo build took 3.95 seconds; its four test-build commands
took 5.85 seconds combined. Coverage compilation took 3.77 seconds, and
standalone compilation took 0.18 seconds. The remaining producer time includes
setup, cache restoration, artifact preparation, upload, and cleanup. The final
macOS Rust shard spent 4m36s executing tests and 46 seconds downloading its
archive, within a 6m03s job. This identifies execution and artifact handling as
the warm-path limits after compilation reuse. Merged coverage remained at
98.0316% regions, 98.9974% lines, and 99.3110% functions, with the same floors
and CRAP gate. These are individual samples, not a guaranteed tail bound.

Cold compilation on the current macOS runner already exceeds ten minutes
before test execution. Reaching ten minutes reliably also requires retained
compatible build artifacts and sufficient macOS runner availability, or a
faster build runner. Sharding execution cannot remove that compilation bound.
The cache and queue constraints must be included in any end-to-end claim.

Do not reinterpret the old job timings as current job budgets or runtime
guarantees. Preserve their source run and raw logs when comparing a completed
parallel run; report both end-to-end elapsed time and the longest required job,
including producer, download, setup, fan-in, and post-job cleanup time.

Workspace development and test profiles set `debug = 0`, so local builds, CI,
and release validation omit debugger metadata. This reduces compilation work and
temporary artifact size, at the cost of file/line and inline-frame detail in
native backtraces. Debug assertions, overflow checks, features, and optimization
levels retain their existing settings. The distributed release profile sets
`strip = "symbols"`, so published CLI and N-API binaries carry no symbol table.
That keeps the npm download small and shortens macOS's scan of a new binary on
its first run. Release panic backtraces therefore show addresses instead of
function names; reproduce them with a local build that sets
`CARGO_PROFILE_RELEASE_STRIP=none`.

The integration shard jobs start `dotnet` once before their tests. The first
start on a fresh runner happened inside whichever test reached it first, and
several started together, so it counted against the CLI's 30-second command
limit. The step prints how long its first and second starts took.

For local debugging, set `CARGO_PROFILE_DEV_DEBUG=2` or
`CARGO_PROFILE_TEST_DEBUG=2` when invoking Cargo to restore debugger symbols.

## Library test compile shards

<!-- cspell:ignore nm_shard_all nm_shard_postgres_source NM_TEST_SHARD codegen nextest CODEGEN dead_code unused_imports -->

`Build standalone library tests` (retired, see below) compiled the default-feature library test
target across three 16 GB `ubuntu-latest` runners. Workspace dev and test profiles
already set `debug = 0`, so this peak is not debugger metadata. Run
`44867392510` recorded one `rustc` at 13,086 MiB (`top_rss=13086MiB`) while
swap was present. Run `44868635492` had no swap, reached 14,147 MiB, and the
kernel killed the compiler (`oom_kills=1`).

A 4-CPU local compile of that same target (Rust 1.100, incremental compilation
off, `-D warnings`) peaked at 14668 MiB. Raising test codegen units from
Cargo's default 256 to 4096 lowered the single compiler to 12537 MiB. 16384
units stayed at 12637 MiB. `CARGO_BUILD_JOBS=1` stops a second compiler from
stacking on that process; it does not shrink the one `rustc`. The library
without its `cfg(test)` modules peaked at 8659 MiB, under the 10240 MiB
ceiling, so the unit-test modules are the remaining cost. The same machine,
with `CARGO_BUILD_JOBS=8` and `rustc` pinned to those 4 CPUs, compiled the
three shards below that ceiling. The heaviest shard peaked at 10164 MiB.
Run `44884243196` recorded the hosted compiler at 9160 MiB
(`top_rss=9160MiB:rustc`) with `oom_kills=0`.

Those modules are split into three compile shards. Only a top-level test
module root is included for `nm_shard_all` or for one of `nm_shard_0`,
`nm_shard_1`, and `nm_shard_2`. That root is a `mod tests` or `mod *_tests`
declared from a module every shard compiles. A module nested inside the root
stays on plain `cfg(test)` and compiles with its parent's shard. A shard
attribute on that child compiles it into no archive: the parent's shard skips
the child, and the child's shard never loads the parent. Modules that
production code or several shards call stay on plain `cfg(test)` and compile
with every shard. A shard's
`rustc` allows `dead_code` and `unused_imports` for the `no_mistakes` and
`no_mistakes_postgres_sql` crates
only, because an item used solely by another shard is not dead in the full
suite. `cargo clippy --all-targets` leaves `NM_TEST_SHARD` unset and still
denies both lints. `crates/no-mistakes/build.rs` sets `nm_shard_all` when `NM_TEST_SHARD` is unset,
which is what local `cargo test` and clippy do. `crates/no-mistakes-invocation/build.rs`
always sets `nm_shard_all`, and `crates/no-mistakes-postgres-sql/build.rs` watches
`NM_POSTGRES_SQL_TEST_SHARD` (used only by the `postgres-source` slice) rather
than `NM_TEST_SHARD`, so Cargo keeps both sibling library artifacts fresh when
`NM_TEST_SHARD` cycles across `0`, `1`, and `2`. The retired job used one
workspace compiler wrapper path per shard, `CARGO_BUILD_JOBS=1`,
`CARGO_INCREMENTAL=0`, zero debug info and 4096 codegen units; the ceiling for
the sampled `rustc` `top_rss` was 10240 MiB.

The compile shards now serve the `PostgreSQL source identities` entry and
local builds. The scoped PostgreSQL job runs the default-feature PostgreSQL
suites. The instrumented workspace suites run the PostgreSQL crate tests and
their consumer contracts.

## Retired standalone library jobs

[#5799](https://github.com/jongleberry/no-mistakes/issues/5799) removed
`Build standalone library tests` (three shards), `Standalone library shard`
(three shards) and the pull-request `Standalone PR library shard` from pull
request, merge-queue and main runs, together with their `standalone-lib`
workspace cache family, retention entries, `tests-gate` handling, the
`rust-standalone` selector output and the archive artifacts. They guarded one
invariant from #2362 and #2419: library unit tests must not depend on a built
CLI binary, so `cargo test -p <crate> --lib` works locally. The main test and
coverage builds always build the CLI and enable every feature, so they could not
see such a regression. The merge-queue run `47496138450` spent 9m10s compiling
shard 1 cold, and the jobs were often the slowest chain.

A separate job that only changes flags was judged not worth its cost. Each
guarantee moved:

- The ast-grep rule `no-cli-binary-in-library-tests` rejects `env!` and
  `option_env!` of `CARGO_BIN_EXE_*`, and `assert_cmd` style `cargo_bin` lookups,
  under `crates/*/src/`. Cargo defines `CARGO_BIN_EXE_*` only for integration
  tests under `tests/`, which the rule does not scan. It runs in `ast-analysis`
  with the other ast-grep rules, and `ast-grep test` locks its cases.
- Default-feature compilation of library and test code stays in the
  `default-feature Clippy` entry of `Rust quality`
  (`cargo clippy --locked -p no-mistakes-core -p no-mistakes --all-targets -- -D warnings`), which
  already compiled every target, tests included, with default features.
  `ci-no-serialization.test.mts` locks that command.
- Running the default-feature library tests stays available locally with
  `cargo test -p no-mistakes-core --lib`. The instrumented suites still run the same
  tests with every feature. The `Rust backstop` workflow
  ([#5791](https://github.com/jongleberry/no-mistakes/pull/5791)) runs the
  default-feature library tests on matching pushes to main in three
  `Library tests (default features, no CLI)` compile shards.

The old retention generations (`standalone-lib-workspace-v*` and
`v*-rust-standalone-lib-v2`) are deleted by the next retention run as retired
producer caches.

### PR Rust profiles and caches

| Job                           | Cargo profile                                                                      | Reuse                                                               |
| ----------------------------- | ---------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| Linux runtime CLI and addon   | `dev`                                                                              | Shared CI workspace snapshot with verified input timestamps         |
| macOS and Windows native API  | `dev` for the CLI and addon, `test` for CLI invocation cases                       | Platform runtime snapshots and the real built or downloaded CLI     |
| macOS and Windows native Rust | `test` for `no-mistakes-invocation`                                                | Dependency caches and exact-commit test archives                    |
| Instrumented Rust tests       | `test`, all features                                                               | Coverage-specific workspace snapshot with verified input timestamps |
| Documentation tests           | `test`                                                                             | Dependency artifacts in a separate doc-test cache                   |
| Package checks                | `dev` without debug symbols for single-pass `cargo check` over unpacked archives   | Dependency-only cache in shared `target/` (workspace artifacts pruned) |
| Rust quality                  | `dev` checks, `test` for source-identity tests, release configuration for warnings | Dependency artifacts and a separate release metadata cache          |

`Check Cargo packages` runs `cargo publish --dry-run --locked --workspace --no-verify`
and then verifies all unpacked `.crate` archives in one `cargo check` pass inside a
temporary synthetic workspace writing to the shared `target/` directory (after pruning
cached workspace artifacts). Because the unpacked crates do not inherit the workspace
debug setting, the job sets `CARGO_PROFILE_DEV_DEBUG=0` explicitly. Full per-crate
`cargo publish --dry-run --locked --workspace` verification (isolated feature sets,
codegen, and linking) remains in `release.yml`'s `validate-packages` job.

The release warnings lane uses `cargo clippy --release` to lint release-only
code, including the ban on direct sqlparser walks. It emits metadata for the
target crates. The shipped CLI and addon use the optimized release profile in
`release.yml`. On a PR, instrumented compilation uses two Cargo slots. The compiler wrapper serializes invocations
for `no_mistakes`, the largest crate, while smaller units can build concurrently.
Other events retain one Cargo slot. Workspace cache matches are opportunities
for reuse. Cargo still rebuilds changed units, and misses take the cold path.

Release validation uses `.github/scripts/rust-validation.sh` for its build,
test, and documentation-test commands. The pull-request workflow uses
that helper for documentation tests. It builds separate library and integration
archives for the instrumented shards. Resumed releases may use historical source
tags without the shared helpers or profile defaults. Release validation checks
out the running workflow's revision (`github.workflow_sha`) separately into
`validation-tools`, then moves that checkout to the runner's temporary directory
before validation. Repository-wide checks therefore inspect only the tagged
source. Cargo runs against the extracted release source in the workspace root.
Release job environment overrides enforce the same symbol-free
profiles for those historical manifests. The tooling checkout never replaces the tagged Rust source or becomes Cargo's
working directory.

## Windows release build timings

On November 27, 2026, release run 46054077976 ([#4773](https://github.com/jongleberry/no-mistakes/pull/4773))
took 46m39s in its Windows native job. Defender exclusion succeeded in four
seconds. Cache setup and a miss took 13 seconds, and Cargo began compiling
16 seconds after updating the registry index. The run’s
`release-timings-x86_64-pc-windows-msvc` artifact recorded 14m43s for the
library/addon compiler unit and 15m27s for the CLI unit.
Neither unit reports a separate linker duration. The PostgreSQL SQL and
`sqlparser` dependency units took 7m55s and 5m06s respectively, with some
overlap across the dependency graph.

The Windows CI comparison (run 46034650109, [#4773](https://github.com/jongleberry/no-mistakes/pull/4773))
also excluded the workspace from Defender and used the default MSVC linker.
Its registry cache hit and its compiled workspace cache missed. Cargo took
7m03s with the unoptimized development profile.

Windows release builds set `CARGO_PROFILE_RELEASE_LTO=false` to limit ThinLTO
to the crate being compiled. This reduces cross-crate optimization work in the
two serial compiler units and may change binary size or runtime performance. The optimized release profile still
builds the CLI and addon together with the default MSVC linker and timings
enabled.
[Cargo profile reference](https://doc.rust-lang.org/cargo/reference/profiles.html#lto).

## Release Rust resource budget

`Validate Rust` serializes Cargo compilation with `CARGO_BUILD_JOBS=1`, including
Clippy, test compilation, documentation tests, and package verification. Development and test
profiles use 256 code generation units, partitioning each compiler invocation into smaller
LLVM units. This is a validation-job override; optimization levels, debug
assertions, and native distribution profiles are unchanged. The test harness
uses four threads, and default Rayon pools use one worker. All-feature workspace
and test-target scopes stay the same. Development/test debug information remains
zero. Incremental compilation remains disabled: the pinned Rust cache action
already sets `CARGO_INCREMENTAL=0`, and the job now declares it explicitly.

The instrumented CI producer also uses one Cargo job after #3533. Release test
compilation is not instrumented, so its memory use must be measured separately.
The #3552 release lost runner communication while `Build Rust tests` was marked
in progress; its unavailable logs do not establish an observed OOM or the last
compiler unit. A controlled four-job ordinary build exceeded a 12 GiB cgroup
budget and ended with `Result=oom-kill`. One job with the default 16 code generation
units also exhausted that budget; the last sampled compiler RSS was 12,123 MiB.
Both terminated samples are censored and provide no completed peak RSS.
The serial failure establishes single-unit pressure; concurrent compilation
adds a further risk without attributing a specific kernel event to the hosted failure.

[Cargo documents these code generation partition defaults](https://doc.rust-lang.org/cargo/reference/profiles.html#codegen-units).
The measured 256-unit build completed under the same 12 GiB/no-swap constraint.

A local controlled observation used source base
`2c43b925ca2da7caa1f91f5309b018097ff04975`, Rust 1.100.0, 24 logical CPUs,
a 32 GiB machine, and a 12 GiB cgroup with no swap. Features, test targets,
optimization level, and zero-debug profiles matched the release build. Local
warning severity was the default; release retains `-D warnings`. Earlier
attempts populated dependency artifacts, so elapsed times are not cold-cache
comparisons. Each row has one observation; censored attempts have no eligible
completed RSS maximum and do not establish a tail bound.

| Validation observation                                  | Outcome           | Elapsed           | Maximum process RSS        | Cgroup peak           |
| ------------------------------------------------------- | ----------------- | ----------------- | -------------------------- | --------------------- |
| Four Cargo jobs, 16 generation units                    | OOM-killed        | Censored at 81 s  | Unavailable                | 12 GiB limit          |
| One Cargo job, 16 generation units                      | OOM-killed        | Censored at 258 s | Unavailable                | 12 GiB limit          |
| One Cargo job, 256 generation units                     | Completed, exit 0 | 387.22 s          | 11,848,820 KiB (11.30 GiB) | 12 GiB, no OOM events |
| Full test scope, four harness threads, one Rayon worker | Completed, exit 0 | 381.98 s          | 1,604,336 KiB (1.53 GiB)   | 2.84 GiB              |
| Documentation test scope                                | Completed, exit 0 | 3.78 s            | 1,349,992 KiB (1.29 GiB)   | 1.32 GiB              |

The successful build's cgroup reached its limit and reclaimed memory; its peak
is a bounded observation, not an unconstrained hosted peak. The largest sampled
workspace process was the library test compiler. The hosted runner class has
16 GB RAM, so serialization and smaller units avoid overlapping that large
compiler with another compile/link unit. Continue inspecting hosted telemetry
as the crate grows.

The successful runtime measurement includes the shared helper's full test-target
scope and snapshot-reference audit. It uses a private temporary directory outside
any Git ancestor and explicitly installed actionlint/ShellCheck versions. Earlier
environment failures were excluded from the successful row: an unrelated `/tmp/.git`
changed fixture discovery, a tool shim lacked a version, and the saved historical
validation-tools fixture needed its sampler forwarder. Documentation-test scope
completed with zero documentation test cases on this source. These observations
cover local validation; the release's isolated PostgreSQL setup remains required.

Every heavy release Rust phase uses the running workflow's resource sampler.
It logs available memory, free swap/disk, OOM counters, memory pressure, and the
largest process RSS at startup, every 15 seconds, and exit. Startup also records
compiler, flags, build/test worker limits, and profile overrides. These samples
are diagnostics, not a substitute for the concurrency budget or a guarantee
that logs survive a disconnected runner.

## Historical CI layouts and bounds

The material below retains earlier workflow descriptions and measurements for
context. Job names, dependencies, and time limits here describe the historical
layouts unless a paragraph explicitly says otherwise; use the current layout
and baseline section above for today's pull-request workflow. Historical
timeouts are collection limits, not current targets or runtime guarantees.

CI runs lint/source checks and package verification in separate jobs. Lint/source
checks retain their 30-minute aggregate budget; package verification has 15 minutes.
The package job retains the locked Cargo publish dry run and npm pack dry run;
neither publishes an artifact. The required `Tests with coverage` aggregate
requires both jobs to succeed, including rejecting cancelled or skipped package
validation. This keeps packaging independent of the several Rust validation
profiles that previously consumed the same lint-job budget.

Lychee checks the README CodSpeed badge image and the rest of the repository's
links. The exact project-dashboard target
`https://app.codspeed.io/jonathanong/no-mistakes?utm_source=badge` is ignored
because Vercel returned HTTP 429 with `x-vercel-mitigated: challenge` for both
HEAD and GET requests on 2026-11-12. The badge destination remains unchanged;
other CodSpeed profiles, paths, query variants, and the badge endpoint remain
checked. The narrow exception is locked by
[`lychee-codspeed-challenge.json`](../../test-cases/rust-validation/fixture/lychee-codspeed-challenge.json).

The merge-queue link checks install Lychee once and share that binary between the
internal and external passes. `lychee-action` always downloads its own copy, so
[`.github/actions/install-lychee`](../../.github/actions/install-lychee/action.yml)
owns the bounded, checksum-verified download and
[`.github/scripts/run-lychee.sh`](../../.github/scripts/run-lychee.sh) preserves the
checker report and empty-input behavior. Keeping installation outside the link pass
means a persistent release-download failure stops before validation as a download
failure rather than being read as a broken-link report. The gateway retry pass treats
HTTP 429 as inconclusive rather than broken: it retries with the existing waits, warns
that link validity is unknown when only rate limits remain, and still fails when any
other error accompanies them.

<!-- cspell:ignore citext -->

Linux catalog tests and release validation share the PostgreSQL setup action.
They require PostgreSQL 18 and the `citext` and `pg_stat_statements` extension
files; an older server cannot substitute for the committed catalog fixtures.
Setup reuses a complete installation and otherwise limits package preparation
to 220 seconds inside the existing five-minute step deadline. APT index errors
remain failures. One recovery attempt may replace the Azure Ubuntu mirror with
the Linux Kernel Archives Ubuntu mirror (`https://mirrors.edge.kernel.org`) over HTTPS
after a matching DNS failure. Recovery replaces active Azure and canonical Ubuntu
archive entries, preserving APT signature verification and unrelated repositories.
A five-second resolver probe checks that configured mirror before APT can stall
without printing a DNS diagnostic. Unrelated repository, signature, package, and
timeout failures still stop setup. Recovery cannot guarantee that the alternate
mirror is reachable.

The setup-policy tests replay saved source configurations and failure transcripts
without changing host packages or contacting a database:

```sh
python3 -m unittest discover -s .github/actions/start-test-postgres -p 'test_*.py'
```

These tests run in the lint job. The coverage and release
jobs still start a real isolated server before running their catalog tests.

Browser timeout-policy qualification retains its 18 acceptance and rejection
cases, 15-second Browser Mode and 20-second Storybook child watchdogs, and
30-second parent test deadlines. Its CI artifact records separate output byte
counts, child exit versus pipe closure, process-group drainage, public reporter
and provider lifecycle boundaries, and bounded owned-process snapshots near a
watchdog termination. Receipt metadata identifies the source, runtime, SDK
versions, runner image, and available CPUs. Diagnostic failures do not replace
policy failures or authorize removal of resources whose group has not drained.

[Historical observations](../../test-cases/browser-child-lifecycle/historical-run.json)
retain both attempts of run `43016434597`: two watchdog terminations followed
by 18 passes on the same source, Node version, and runner image. Those killed
samples are censored. Their test durations do not identify the failed child
stage or establish completed runtime or resource maxima. The passing 4 ms
Chromium body in one killed child does not establish that shutdown completed.
The three outer test files can launch independent browser children concurrently;
each child's `--maxWorkers=1` only bounds that child's SDK workers.
The qualification matrix retains the current Node 24 lane and adds an exact
Node 24.22.2 control matching the historical failure. Both run the same 18 cases
and deadlines, retain separate artifacts, and complete independently so a failed
sample does not cancel the other runtime's evidence.

The real-addon API steps load `inline-owned-member-api.test.js` through
`real-napi-api.test.js` on Linux, macOS, and Windows with
`NO_MISTAKES_TEST_NAPI_ADDON_PATH` pointing to the compiled addon. This exercises async CJS/ESM method-acquisition parity; ordinary
JavaScript discovery alone skips the native behavior test without that addon.
Those steps also run `sql-verdicts-api.test.js` to compare async CJS/ESM check
reports with the sibling compiled CLI, including SQL advisory aggregation.
The Linux JavaScript job builds the CLI before the addon so both artifacts are
available to these parity tests, as in the native platform matrix.

When a Rust rule changes findings or advisories, its compiled API parity tests
cover it alongside its Rust snapshots; run the ones you add or change. The
declaration checks and ordinary JavaScript discovery do not execute the native
rule implementation.
For PostgreSQL catalog bounds, build the CLI and addon as above, copy the shared
library to a `.node` file, then run the focused CJS/ESM/project-report replay:

```sh
NO_MISTAKES_TEST_NAPI_ADDON_PATH=/absolute/path/to/no-mistakes.node \
  node --test packages/no-mistakes/scripts/postgres-catalog-bounds-api.test.js
```

Keep the compiled CLI beside the addon when running the broader SQL verdict
parity suite.

<!-- cspell:ignore libtest pkgcfg RUSTC -->

The native macOS and Windows jobs also run `suite_cli_postgres` tests matching
`cli_postgres_snapshot_` and `cli_mrf_snapshot_`, and `suite_cli_package_config`
tests matching `cli_pkgcfg_snapshot_` and `cli_rrb_snapshot_` (the lexical,
Playwright, and shellcheck empty-`PATH` cases, so `sourceLine` text is checked on
all three operating systems). These replay the committed PostgreSQL,
markdown, Rust, file-rule, and package-config JSON snapshots without updating
them; each case compares normalized output at `--jobs 1` and `--jobs 2`. The
markdown, Rust, and file-rule modules are registered in the postgres suite, and
the `cli_rrb_snapshot_` subset in the package-config suite, so
those jobs do not also compile `suite_cli_rules` inside the bounded native step.
Linux runs the same cases in the full Rust coverage suite.

Native macOS and Windows jobs have a 50-minute aggregate deadline, separate
20-minute native CLI/addon build and exact-target test-precompile steps, nine
minutes for platform Rust execution, and ten minutes for the real-addon API
step. The Linux limits are in
[Linux test step limits](#linux-test-step-limits).

[Saved before and after observations](../../test-cases/rust-validation/fixture/macos-native-test-precompile-baseline.json)
record about 415 seconds of test-profile compilation within the earlier
635-second macOS Rust step. The first completed precompile run separated that
work from execution on both platforms:

| macOS phase                                       |       Before (`43130895963`) | After (`43136071692`) |
| ------------------------------------------------- | ---------------------------: | --------------------: |
| CLI/addon build, then precompile after the change |                        406 s |               1,034 s |
| Platform Rust step                                | 635 s, including compilation |      194 s, execution |
| Real-addon API step                               |                        191 s |                 174 s |

Compilation moved into the build step; these two hosted observations do
not establish a total-work speedup. The first Windows run spent 548 seconds in
build/precompile, 420 seconds executing Rust tests, and 338 seconds in the API
step. Both execution logs had no `Compiling` lines; their Cargo `Finished`
durations remained at or below 0.61 seconds on macOS and 0.47 seconds on Windows.
The latest macOS timeout is recorded in
[the split-step evidence](../../test-cases/rust-validation/fixture/macos-native-build-timeout-split.json).
Its combined build step reached 1,514 seconds and was censored. The native CLI
and addon Cargo build finished in 938.762 seconds, with 3.25 GB maximum RSS and
no swaps. The following `macos_invocation` test-profile compile had run for at
least 573 seconds when the step ended; its first target had not finished. Rust
1.100.0 was also used by the previous completed run, so the logs do not identify
a compiler-version regression. During the native build, samples reached a
one-minute load average of 56.20 and free memory of 53,755,904 bytes. During
test precompilation, the sampled load peaked at 23.89 and free memory reached
67,420,160 bytes. These samples do not establish that contention caused either
duration.

The build and precompile now have independent deadlines so a slow addon build
does not consume the test-compilation allowance and a failure names the phase
that stopped. The 20-minute native build deadline gives 261 seconds beyond the
latest completed Cargo build. The precompile deadline exceeds both the 573-second
censored compile and the historical 778-second first-harness maximum. Those
observations do not show that the latest test compile finished within 20 minutes.
Test targets and execution filters remain the same. The compiled-artifact cache
is saved only after both steps succeed; diagnostics upload after failures.

The first completed run with separate compile phases is recorded in the
[saved split-step evidence](../../test-cases/rust-validation/fixture/macos-native-build-timeout-split.json). On macOS ARM64 run `43325677764`, the native build took 346 seconds,
test-target precompilation took 398 seconds, platform Rust execution took 204
seconds, and the API step took 178 seconds (637 passed, two skipped). The full
job took 1,256 seconds. This confirms the split completed within the configured
20-minute per-compile-step, nine-minute Rust, ten-minute API, and 50-minute job
limits on that runner; one successful sample does not establish a tail-time
guarantee.

The 50-minute job still bounds the full workload. The latest censored combined
step had already consumed 1,514 seconds. Adding the largest completed Rust and
API steps (420 and 338 seconds), 148 seconds of measured non-work overhead, and
the 120-second post-job reserve totals 2,540 seconds, leaving 460 seconds in the
job cap. Because the current compile was censored, this is a measured lower
bound, not proof that its remaining compilation fits. The independent step caps
are ceilings, not an aggregate runtime prediction; the aggregate timeout remains
the final bound. These observations are censored outcomes, not duration-tail
guarantees. The initial 30/8/10-minute phase and 60-minute aggregate collection
caps remain in the saved evidence as historical settings.

The native build step builds the CLI and addon. The following precompile step
compiles precisely the platform test targets with `cargo test --no-run`, one
target at a time.
[The shared target list](../../.github/scripts/native-rust-tests.mts) supplies both
compilation selectors and every existing execution filter. All phases keep the
same default features, flags, and target directory, building
`-p no-mistakes -p no-mistakes-napi` together. Test execution remains in the following step. Separate
per-target diagnostics retain each Cargo command, `Finished` timing, verbose
output, process samples, and Cargo timing report, including partial failed builds.

A compiled-artifact overlay caches `target/debug` and `target/.rustc_info.json`,
then restores after the dependency cache and saves
immediately after successful compilation, before the dependency action's post-job
cleanup prunes workspace test artifacts. Its immutable source-SHA key also
includes the platform, compiler cache key, Cargo manifests and lockfile, workflow,
and build helpers. A matching configuration prefix may restore an older source
entry; Cargo still validates source fingerprints and rebuilds stale inputs.
Precompilation moves that work earlier within the job and does not promise that
workspace artifacts survive changed source without recompilation. The dependency
cache still warms a first overlay miss. The overlay excludes previous API reports, diagnostics, and Cargo timing reports.
It retains test binaries,
`deps`, and `.fingerprint` entries that the dependency cache otherwise prunes.

Saved observations in `test-cases/rust-validation/fixture` record job metadata
and log excerpts from the supplied hosted runs. Five green macOS builds took
348–581 seconds, while two builds reached the former ten-minute deadline. A
same-head comparison later completed the native build in 462 seconds, while
its rerun reached the 12-minute build deadline. Both attempts had an exact Rust
cache hit, used Rust 1.99.1 with LLVM 23.1.1, and ran on the same macOS 15.8.2
image. This does not identify the source of the variance: CPU and RSS samples
and linker phase timings are unavailable, and only the successful attempt
reported a linker warning. The failed attempt is censored, not a completed
runtime measurement. One completed and one censored sample do not establish a
tail bound. Completed platform Rust steps reached 853 seconds. The former 15-minute
build cap added headroom while keeping the build bounded and preserving native
coverage; it is not a runtime guarantee or a diagnosis of the variance. The former
Rust step reserved 120 seconds beyond those completed observations.

The native build wrapper retains Cargo's verbose output and `--timings` report,
the Rust cache-hit result, compiler/linker versions, runner image and CPU/memory
metadata, and periodic local compiler/linker CPU and RSS samples. Each
`processes.jsonl` sample keeps the process probe status and any stderr the
probe returned. When `ps` or PowerShell is missing or times out, that record
also keeps the probe error string. A successful probe omits the error field.
macOS also records `/usr/bin/time -l` wall/user/system time and peak RSS for
completed builds.
A small shell converts Cargo signal termination to its conventional failing exit
status before BSD `time` observes it. This preserves a killed Cargo command's
status instead of BSD `time` returning its own signal-handling error. The saved
SIGKILL subprocess tests require `exitCode: null` and `signal: "SIGKILL"` for a
direct child on non-macOS. On macOS they require the normalized `exitCode: 137`
and `signal: null`. A separate external exit-137 control preserves that numeric
failure without treating it as raw signal metadata.
The `native-build-diagnostics-*` artifact is uploaded after failed or cancelled
builds as well; a killed build may lack a terminal resource record. Those partial
samples remain diagnostic evidence, not completed-run resource maxima. Build
errors and cancellation still fail the job; there are no automatic retries.
Log failures are reported on stderr and, when possible, in `log-error.txt`.
Compiler output and Cargo's exit status remain independent of log completion.
<!-- cspell:ignore backpressure -->

The output tee honors each destination's stream backpressure. A slow console
pauses its corresponding Cargo pipe, while a slow shared log can pause both;
buffering is limited by stream high-water marks and in-flight chunks. A failed
destination is detached so healthy destinations can keep draining. Cancellation
allows one second for healthy writes to flush, then discards pending writes to
stalled destinations and drains the child pipes,
preventing a missing `drain` event from trapping the wrapper after Cargo exits.
Normal completion retains all output and lets the log flush; compiler stderr is
never redirected into stdout. Saved prolific-writer and slow-destination fixtures
exercise these cases in `node --test .github/scripts/build-native.test.mts`.

Earlier observations justified the former 35-minute native job exception. The
current 50-minute exception covers the measured phase bounds and aggregate
reserves above. It remains below the sum of every step deadline; each individual
step remains within the aggregate. These budgets are safety bounds, not runtime
guarantees or sums of independently observed maxima.

Windows run `42660408988` passed 629 tests in 357.59 seconds but reached the
six-minute API-step deadline. Its separate fixture requires 30 seconds for
startup and teardown beyond the reported test duration, within a seven-minute
cap. JavaScript run `42661762209` passed 828 tests in 175.36 seconds before
the 12-minute job cancelled. Its observed 548 seconds before the API step,
new 240-second API budget and 120-second post-job reserve require 908 seconds,
within the new 16-minute job cap. Timeout observations remain censored failures;
they are not completed-runtime guarantees. Independent step maxima are not
summed to estimate aggregate runtime.

The standalone library job keeps its 20-minute aggregate deadline and raises
the library test step from 10 minutes to 12. Dependency bumps missed the exact
Rust cache key and restored only the shared prefix. Three completed cold-cache
steps took 334, 540, and 562 seconds. The longest, run `42661544370`,
compiled in 4 minutes 27 seconds and passed 13,311 tests in 294.18 seconds.
Rust run `42689557466` compiled in 4 minutes 12 seconds and passed 13,319 tests
in 287.54 seconds. npm run `42675707910` restored a full cache match, compiled
in 5 minutes 1 second, and passed 13,319 tests in 298.63 seconds, then the
10-minute step timed out before the process could exit. That censored outcome
is not a completed step. Reserving 120 seconds beyond both the longest
completed cold-cache step and that compile-plus-test work requires 720 seconds.
The slowest observed setup before the step was 42 seconds. Adding the
720-second step and 120 seconds for cache cleanup requires 882 seconds, which
the existing 20-minute job still covers. The job remains below the sum of its
step deadlines, and the step remains within the job. These observations do not
guarantee future runner runtime.

Compiled Vitest workers use independent invocation locks. Linux keeps a private
`XDG_RUNTIME_DIR`; macOS and Windows use the existing Cargo test marker
`CARGO_BIN_EXE_no-mistakes` to select a lock keyed by process ID. Calls within
one process still contend, and explicit planning-artifact locks retain their
normal behavior. Saved process fixtures verify both contention and independent
CLI execution. Production invocation locking is unchanged.

Lock-status and close-release unit tests run their original assertions in an
isolated exact-test subprocess. That process does not spawn children while its
lock is held, so unrelated parallel tests cannot fork with its lock descriptor.
Both cases still close the handle with `drop`; they do not substitute an explicit
unlock for close-release coverage.

The saved Unix diagnostic reproduces descriptor retention during a controlled
fork-before-exec window:

```sh
rustc --edition=2021 fixtures/invocation/lock-inheritance/probe.rs -o /tmp/nm-lock-probe
/tmp/nm-lock-probe
```

It pauses a child before exec, closes the parent's lock handle, and verifies that
the lock remains held until the child executes and exits. On Linux it also
checks that the child's inherited descriptor points at the exact lock path.
This demonstrates the retention mechanism; the original intermittent CI failure
was not instrumented, so its cause remains unproven. Production lock behavior,
CLI/N-API contracts, and rule diagnostics are unchanged; rule-output snapshots
and public-surface additions do not apply to this test-infrastructure change.

The readable-watchdog regression uses a parent/child start handshake instead of
assuming the final timeout snapshot will be delivered before exit. Timeout
snapshot collection has a 75 ms bound and stderr delivery is best-effort, so
runner scheduling can legitimately omit a final progress line even when the
pipe is readable (issue #3539). The parent drains stderr concurrently. In progress
mode it must receive a real snapshot with the active `analysis.waiting` span;
plain and timings modes publish a readiness marker. The helper blocks on stdin
until the parent acknowledges readiness, then arms the unchanged 150 ms watchdog
inside the active span. Startup has its own bounded wait, exit still has a
four-second backstop, and failures kill and reap the helper. The test still
requires exit 124, the timeout diagnostic, and progress only when enabled.
No fixture input is synthesized: this regression exercises process ordering
through the existing Rust test helper, in both the library and native macOS
harnesses. Repeat the exact test binary under CPU contention to exercise the
handshake without rebuilding or configuring retries.

Watchdog test failures retain child stderr and measured stage timing after the
helper is killed and reaped. This includes failures before readiness, so a hosted
failure can be investigated without rerunning CI to recover missing evidence.
A saved synthetic stderr case and diagnostic snapshot pin the failure context;
they do not change the production timeout or best-effort progress contract.

Linux real-addon jobs select the full Linux inventory in the
[shared file catalog](../../.github/scripts/native-api-files.mts), while the
platform jobs keep their narrower inventory. The
[case partitioning script](../../.github/scripts/native-api-shards.mts) collects actual test
names, including umbrella imports, before partitioning them. Vitest reads the
filter from the saved shard plan to accommodate long Windows test lists. Splitting files
alone leaves the large umbrella suite concentrated in one job. Each Linux
matrix member retains serial file execution and its enforced timing report;
the `JavaScript tests` aggregate requires the whole matrix to succeed. Shard
artifacts include the collected inventory and selected names so omissions and
duplicate execution can be checked.

Each real-addon step writes Vitest JSON to `target/native-api-tests.json`.
The [timing helper](../../.github/scripts/report-native-api-tests.mts) adds the
slowest tests to the job summary and writes every test's status and duration to
`target/native-api-tests-durations.csv`. The `native-api-tests-*` artifacts retain
the JSON, CSV, and Markdown summary, including available results after failures.
Real-addon files run one at a time through the
[Vitest configuration](../../vitest.config.js). Each native process owns a Rayon
pool that can use the available CPUs; parallel test-file forks would measure
competition between those pools as part of an individual test's wall time.
Ordinary JavaScript tests keep file parallelism, and each native analysis keeps
its configured Rayon parallelism. Native shards and independent CI jobs can
still run concurrently. This timing isolation also avoids charging several
files for the same local scheduling delay. It cannot exclude pauses imposed by
the host, so retained wall timings remain diagnostic evidence rather than a
CPU-work measurement.

On Linux and macOS, an isolated native call that uses 5,000 ms or more of
process CPU time fails this check. Wall time is informational. On Windows,
the helper runs with `--report-only` and warns when a passing test takes
5,000 ms or more of wall time, keeping the timings in the summary and
artifacts without failing the run. Missing or malformed reports still fail
on every platform. The existing Vitest timeouts and test-failure gates remain
unchanged; no test retries are configured. The
[timing integration test](../../.github/scripts/native-api-timing.integration.test.mts)
runs a saved delayed body through Vitest and verifies that the enforced reporter
rejects its real measured duration while retaining the report artifacts.

The real-addon parity suite loads its CommonJS and ESM facades in a file setup
hook. The hook timeout covers addon initialization, and the per-test timing
gate measures the fixture cases after setup.

The [forbidden-lint-suppression parity matrix](../../packages/no-mistakes/scripts/api-tests/forbidden-lint-suppressions-native.js)
runs each case outside the checkout so discovery can use the saved fixture
without reading the checkout's Git index. Each case checks that CommonJS and
ESM expose the same standalone and batched functions. It runs one standalone
check through CommonJS, one batched check through ESM, and one CLI check,
then compares the full reports. Canonicalizing the fixture path keeps
parser-failure paths consistent when the operating system exposes an aliased
temporary directory.

Name independent fixture cases separately in real-addon parity matrices. Each case
retains all job/API variants and assertions; the per-test timing gate and
platform API-step deadlines continue to apply. Reports then identify the slow case.
The annotation append case previously bundled twelve analyses across report,
advise and ignore policies; main run `42637458882` took 5,073.4 ms and failed
the 5,000 ms gate. Registering each policy independently retains all twelve
analyses, CJS/ESM and CLI parity checks, suppressions and work-count assertions.
The timing threshold and enforcement modes are unchanged.

The Linux and macOS N-API shards enforce 5,000 ms of process CPU for each isolated
call in the native lock trace. CPU includes libuv and Rayon workers and
excludes time spent off CPU while the runner is busy. Calls that overlap
another traced call in the same process supply wall-time diagnostics only,
because they share the CPU counter. The shard report still lists passing
tests over 5,000 ms wall time and their estimated lock waits. A shard fails
its CPU gate if the trace yields zero measurements. The macOS report retains
the trace so a slow CLI launch can be distinguished from CPU spent in the addon.

The local-action-checkout parity matrix also registers its six saved fixtures
independently. One bundled test ran four async API analyses and one CLI process
per fixture (30 analyses and six CLI launches in total). Discovery can invoke
local `git ls-files`; checkout references in fixture YAML do not perform network
access or clone repositories. Issue #3515 recorded a passing 6,643 ms bundled
case rejected by the 5,000 ms gate under runner load. Each fixture now retains
CJS/ESM `check`, CJS/ESM `analyzeProject`, CLI output and exit-status assertions,
including passing and suppressed controls. All six cases still run in the
real-addon suite under the same 5,000 ms gate; no exemption or retry is added.

The production-export test-only parity test runs all five saved fixtures under
one 5,000 ms budget. It copies each saved root to a temporary project, so
discovery can inspect the fixture without reading the checkout's Git index.
For each fixture it compares standalone CommonJS and ESM checks, batched
reports from both facades, and the CLI report and exit status.

When the `main` ruleset requires the merge queue, pull requests reach main only
through it. Test CI runs both required checks on the exact commit main receives.
On `merge_group`, JavaScript shards and the selected Rust tests run without
coverage instrumentation or LCOV export. Pull requests enforce changed-line
coverage before entering the queue. Test CI still runs on each
push to main, because pull request runs restore only caches saved on main:
caches saved on a merge queue ref are not visible to pull requests. A push to main
builds and saves caches only. It skips the tests, coverage gates, lints, and the
aggregate `Lint and source checks` and `Tests with coverage` jobs, so main has
no separate green signal from Test CI: the merge queue is the gate. Pushes to
`ci/cold-build` and `ci/warm-build-*` measure the full suite, with Rust tests
uninstrumented, and still run everything else. The jobs that still run on a push to main are `changes`,
`quality-source` (pnpm and wheel caches), `quality-rust` (Clippy and validation
caches on `main`; the `default-feature Clippy` and PostgreSQL source identities
steps still skip on `main` pushes), `linux-runtime`, `ast-analysis` (ast-grep release
zip), `docs-tests` (builds the workspace libraries that documentation tests reuse with `rust-validation.sh
doc-build` and runs no documentation tests, so that cache stays fresh),
`native-test-build`, `native-rust-tests-macos`, `native-api-tests`,
`native-api-tests-macos`, `rust-coverage-build`, `rust-tests-merge-group-build`, and
`retain-caches`; each runs only its build and cache steps.
[`ci-push-cache-only.test.mts`](../../.github/scripts/ci-push-cache-only.test.mts)
locks this set. Main pushes
group by ref without cancelling. A started run finishes and saves its caches,
and GitHub keeps only the newest waiting run, so a main push superseded while
waiting gets no run. Cancelling the run in progress would stop caches from
being saved while merges land steadily.

A merge group selects Rust test targets the way a pull request does. The
`changes` job diffs the queue's base commit (`github.event.merge_group.base_sha`)
against the merge-group commit through `push-diff-base.mts --merge-group-base`.
Only the Rust scope uses that base; the other path scopes keep full scope on a
merge group. The diff feeds the crate selector, so the
`Rust tests (lib|integration, merge queue, N/M)` matrix runs `cargo nextest run`
on the changed packages plus their reverse dependencies (`-p` arguments from
[`rust-package-args.mts`](../../.github/scripts/rust-package-args.mts) and [`rust-merge-queue-shards.mts`](../../.github/scripts/rust-merge-queue-shards.mts)) instead of
`--workspace`. A base that is missing, is not
an ancestor of the merge-group commit, or cannot be fetched falls back to full
scope, as does any change to `Cargo.lock`, the workspace `Cargo.toml`,
`rust-toolchain.toml`, `.cargo/`, or `.github/` (shared CI scripts, workflows,
and actions, except the two paths the selector maps to `no-mistakes`), and any
path no crate owns. Each target group (`lib` and `integration`) compiles once in
`rust-tests-merge-group-build` or `rust-tests-merge-group-build-integration` with
the verified `merge-queue-workspace-v2` cache (`opt-level=2` for external
dependencies and 64 codegen units for
`no-mistakes`) and uploads a `cargo-nextest` archive (`rust-tests.tar.zst`) with
SHA-256 verification. On pushes to `main`, `rust-tests-merge-group-build` warms
both groups sequentially (`--no-run`), prunes units that neither group used, trims test executables, and saves
`merge-queue-workspace-v2` without uploading an archive. The shard runners
(`4` `lib` shards in `rust-tests-merge-group` and `5` `integration` shards in
`rust-tests-merge-group-integration`) download their group's archive by the
producer's artifact ID and verify its upload digest. Curl aborts a transfer
that stays below 512 KiB/s for 15 seconds. The first attempt also stops at 120 seconds even above that rate. One retry starts from byte zero
after a transient network or service failure, within the shared 285-second
deadline for transfer, verification, and extraction. Each attempt logs its
bytes and elapsed time. An exhausted transfer or a digest mismatch fails the
shard. Each runner lists
the archived test inventory and runs a weighted `cargo nextest` partition (`ci` profile) using
[`rust-coverage-timings.json`](../../.github/scripts/fixtures/rust-coverage-timings.json)
without recompiling. The `ci` profile names a slow test every minute and stops
it after three minutes. nextest can also hang before its first test, while it
lists the tests
([nextest-rs/nextest#3444](https://github.com/nextest-rs/nextest/issues/3444)).
Normal shards start a test within a second, so a run without one after 60 seconds
is diagnosed, stopped and started once more. The listing before the run can hang in
the same way. It takes 4 to 16 seconds, so it is also stopped after 60 seconds and
started once more. Each repeat adds a warning to the run page. After the first test
nothing is repeated, so a failing or hanging test still fails the shard. The diagnosis reads
`/proc`, because the runner image has no debugger. Cargo rejects `--test '*'` when no
selected package has an integration test target, so the integration producer drops
packages with neither a bin nor an integration test, archives `--bins` alone
when no selected package has an integration test, and writes an empty verified
bundle when nothing is left so shard jobs pass cleanly. A merge group with no Rust-relevant path skips the Rust jobs, and
`tests-gate` accepts a skip only when the matching scope output is `false`.
Required check names are unchanged. macOS and Windows jobs share the native scope,
as they already do on pull requests. A merge-queue run on December 5, 2026
(run `47496796744`) took 9m58s: the library shards and the standalone build, each
7 to 8 minutes, were the critical path, and the next-slowest job (Windows N-API
tests) finished in 3m10s. The standalone build has since been removed from the
queue ([Retired standalone library jobs](#retired-standalone-library-jobs)), so
the nextest matrix is the Rust critical path. A selection that includes
`no-mistakes` compiles most of the workspace but tests only the selected
packages and their reverse dependencies; a full-scope group tests the whole
workspace. The queue has one more `lib` shard than pull requests: its
`lib` shards were already balanced and finished last
([#8608](https://github.com/jongleberry/no-mistakes/issues/8608)), so only a
smaller share of the tests per shard could move the end of the run.

The backstop for a selector miss is the
[`Rust backstop`](../../.github/workflows/rust-backstop.yml) workflow. It builds
and archives both groups once (`rust-tests-build` and
`rust-tests-build-integration`) and runs the same four `lib` and five
`integration` weighted partitions over `--workspace` on matching pushes to main (and
on manual dispatch), plus three `Library tests (default features, no CLI, N/3)`
shards. Each runs `cargo nextest run --locked -p no-mistakes-core --lib` with default
features, `NM_TEST_SHARD` set to its compile shard, `CARGO_BUILD_JOBS=4`, 4096 codegen
units, a 20-minute step timeout and no cache save. One compile of the whole target peaks at
12.5 to 14.7 GiB (see [Library test compile shards](#library-test-compile-shards)),
so the shards stay. The step prints each job's peak resident memory, runs nextest without `CARGO_BIN_EXE_no-mistakes`, and fails if `target/debug/no-mistakes` exists afterwards, so the run proves the no-CLI guarantee. These shards are
the post-merge check for the library-without-CLI mode that the queue and
pull requests no longer build; the ast-grep rule `no-cli-binary-in-library-tests`
and the `default-feature Clippy` check guard it before a merge. The backstop runs
on push rather than on a four-hour schedule so a miss is reported right after the
merge that caused it, not sampled. The workflow is separate from Test CI because Test CI
only builds caches on a push to main. Its concurrency group uses
`rust-backstop-${{ github.ref }}` for pushes and
`rust-backstop-dispatch-${{ github.run_id }}` for `workflow_dispatch`, with
`cancel-in-progress: false`: a running backstop is never cancelled, GitHub keeps
at most one pending push run so a burst of merges collapses into the running run
plus one run for the newest commit, and manual dispatches never displace a
pending push run and skip `push`-only failure reporting. The
backstop only restores the Rust cache (`save-if: "false"`), so it does not
compete with Test CI's push-time cache saves for a key. A failed push run opens
(or comments on) an open `ci` issue titled "Rust backstop failed on main" with
the run and the commit linked, because a failed push run notifies only the
pusher, often the merge queue. Its shards fetch their bundle with
[`download-rust-test-bundle.py`](../../.github/scripts/download-rust-test-bundle.py),
as the queue shards do, so a stalled transfer is dropped and resumed instead of
failing the run and reopening that issue without a failed test.
[`rust-crate-scope.test.mts`](../../.github/scripts/rust-crate-scope.test.mts)
locks the base wiring, the fail-open inputs, the gate skips, and the parity of
the backstop matrix with the queue matrix.

The merge-queue Rust pipeline builds one verified nextest archive per target group
and splits execution across weighted shards (`4` for `lib` and `5` for
`integration`). Previously each shard runner compiled independently from
shared caches; building once per group eliminates the redundant Rust compilations
while splitting the longer integration suite across 5 balanced shards.
`Tests with coverage` waits for both producers and both shard matrices.

Two GitHub Actions runs replayed the merge-group job conditions on the
same source tree after #5714. They reached `Tests with coverage` in 17m29s
before sharding and 8m57s after.
Combined Rust runner time rose from 26m49s to 33m12s. Both runs passed the same
Rust tests by binary and name. The sharded run's slowest Rust job finished
three seconds after the macOS native API job.
Baseline run 47269757420 and sharded run 47269758223, measured in
[#5721](https://github.com/jongleberry/no-mistakes/pull/5721).

On December 4, 2026, a paired library replay (run 47287237498, [#5758](https://github.com/jongleberry/no-mistakes/pull/5758))
ran two and four shards in the same workflow on one revision. All six runners
missed the dependency cache. The library lane finished in 10m28s with two shards
and 8m09s with four. Both arms passed the same 16,159 tests by binary and name.
Combined library runner time rose from 20m36s to 30m47s. The replay measures
the library lane. In the live queue, the gate also waits for integration,
native, and standalone jobs.

Test CI cancels superseded in-progress runs only for pull requests. Merge queue
groups each run on their own temporary ref, so each gets its own concurrency
group, and the macOS jobs use per-run slots on every event. Push branches group
by ref. Manual `workflow_dispatch` runs use a per-run group
(`dispatch-<run_id>`) so pushes never replace a pending dispatch.
Merge queue runs use full scope. The focused GitHub Actions rules step inside `crate-tests`
(`Rust crate tests`) is skipped on `merge_group` (and the job itself skips main pushes): the
merge-queue workspace `--lib` partitions of `rust-tests-merge-group` already
run the `no-mistakes-rules-actions` unit suite (the crate has no feature
variants), so `tests-gate` ignores `ACTIONS_RULES_REQUIRED` on `merge_group` when checking whether `crate-tests` may skip. A skip on any
other event that selected the crate still fails the gate.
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

| Workflow | Rust source | JS rule | CI build docs | Cargo.lock | CI script |
| --- | --- | --- | --- | --- | --- |
| [Rust backstop](../../.github/workflows/rust-backstop.yml) | Yes | No | Yes | Yes | Yes |
| [Crates, documentation and native platforms](../../.github/workflows/rust-main.yml) | Yes | No | Yes | Yes | Yes |
| [JavaScript and Linux N-API](../../.github/workflows/javascript-main.yml) | Yes | Yes | Yes | Yes | Yes |
| [Timeout policy browsers](../../.github/workflows/browser-main.yml) | No | No | No | Yes | Yes |
| [Source, lint and AST checks](../../.github/workflows/quality-main.yml) | Yes | Yes | Yes | Yes | Yes |
| [Benchmarks](../../.github/workflows/benchmarks.yml) | Yes | No | No | Yes | Yes |

The examples use the PostgreSQL SQL library, the ESLint component functions
module, this page, the workspace lockfile and the Rust scope script.
Rust and JavaScript tests read documentation. The Linux addon is built from Rust.
[`workflow-contract.test.mts`](../../.github/scripts/workflow-contract.test.mts)
checks the example paths and requires a suite for every tracked file except
the explicit documentation exemptions. Shared toolchains, lockfiles and CI
scripts trigger all suites.

Benchmarks run in the dedicated
[Benchmarks workflow](../../.github/workflows/benchmarks.yml), which triggers on
`pull_request` and pushes to `main`. Its `changes` job resolves the diff base
with [`push-diff-base.mts`](../../.github/scripts/push-diff-base.mts) and
selects shards with
[`benchmark-change-scope.mts`](../../.github/scripts/benchmark-change-scope.mts),
supporting pull-request opt-in markers. On main the workflow's path filters
select all shards together. The `bench` producer builds the benchmark binaries on
`ubuntu-24.04-arm`, followed by the `benchmark-shards` matrix (one job per
shard), `frontend-lifecycle-smoke`, and the `Benchmarks` gate (`benchmark-gate`),
with per-job `id-token: write` on the shard and smoke jobs. Concurrency is
grouped per pull request (cancelling superseded PR runs) and per ref on `main`
(`cancel-in-progress` false, so a started `main` run completes while GitHub
keeps only the newest waiting `main` run). `Benchmarks` is not a required check,
and cache retention tracks each handoff cache's source run by ID so an active
run keeps its handoff.

The lint/source job retains its 30-minute aggregate deadline and existing step
deadlines. Before package verification moved to its own job, an observed combined
run spent about twelve minutes on setup and checks before reaching the ten-minute
Cargo package step. The former 15-minute combined budget left too little time
for packaging, npm checks, and cleanup; splitting the job does not shorten the
remaining source-check budget.

The Rust coverage job has a 30-minute aggregate deadline. In the same observed
run, all 14,669 Rust tests, documentation tests, snapshot auditing, and coverage
quality gates passed, and the Codecov upload (since removed) finished about 19 minutes 48 seconds
after the first runner log. The former 20-minute job deadline then cancelled
post-job cache cleanup. Those completed checks passed, but the aggregate job
was still cancelled. The extra budget reserves cleanup time; step deadlines,
98% project floors then in use, and failure behavior stayed the same. These observations
are censored job outcomes, not completed-job timing guarantees.

The coverage test step has a 22-minute deadline and the job a 40-minute one.
On 2026-11-11, successful runs spent 9.5 to 12 minutes in that step, while four
of nine recent runs on unrelated branches hit the former 15-minute step
deadline. In run 43087735058, every test binary passed, and the step was
cancelled at 15 minutes 10 seconds while the last binary finished. No test hung;
the suite is close to the deadline on slower runners. Setup takes about seven
minutes before the step starts, so the job deadline grows with the step.

To investigate slow Rust tests, the CI log reports elapsed time for each test
binary. For individual library test timings under coverage, run the following
locally with the same toolchain and a dedicated target directory:

```sh
RUSTC_BOOTSTRAP=1 cargo llvm-cov --locked -p no-mistakes-core --all-features --lib --no-report -- \
  -Z unstable-options --report-time --skip test_run_without_test_argv_uses_real_cli_args
```

The unstable libtest timing option is diagnostic only; CI retains the normal
test command. The skip excludes two tests that intentionally parse the actual
process arguments and would reject the timing flags. Configure the test PostgreSQL
URL as in CI to include live catalog cases. Record worker count, host load, and
tool versions when comparing runs: individual elapsed times overlap under parallel
execution and do not add up to the binary's elapsed time.

## Hosted measurement

Run `38332918032`
built source `202d9ca7140af38c38bc8b49f5ec700998b6029b` plus only the experiment
workflow (measurement commit `1d68ff3807c2c65556a79877d6e867c3890fb819`) with
Rust 1.96.0 on two four-vCPU `ubuntu-latest` x86 runners. Each runner used a
fresh Cargo target directory per profile, default features, and `-D warnings`.
The orders were debug 2 then 0, and debug 0 then 2. Dependencies in the Cargo
registry could be warm for the second build; reversing order checks that bias.

| Workload                        | Runner A: debug 2 / 0     | Runner B: debug 2 / 0     |
| ------------------------------- | ------------------------- | ------------------------- |
| Clean CLI wall time             | 203.31 / 155.24 s         | 188.08 / 147.51 s         |
| CLI user + system CPU           | 532.74 / 392.94 s         | 494.74 / 369.29 s         |
| CLI peak RSS                    | 8,280,396 / 5,297,704 KiB | 8,056,056 / 5,316,976 KiB |
| Addon wall time after CLI build | 108.84 / 73.13 s          | 104.67 / 69.44 s          |
| Addon user + system CPU         | 223.39 / 138.56 s         | 216.31 / 127.43 s         |
| Addon peak RSS                  | 7,582,760 / 5,475,844 KiB | 7,514,576 / 5,562,584 KiB |

CLI size fell from 1,022,593,496 to 241,485,928 bytes; addon size from
972,375,904 to 222,004,936 bytes. Complete target-directory size fell from
6,037,581,967 to 2,046,593,000 bytes. Both runners produced identical size
results. CLI version output and the addon's async version response matched.
The ordinary CI tests provide broader behavior validation.

This is two paired observations, not a build-time guarantee. The addon step
rebuilds the library with N-API enabled after the CLI build, so its timing does
not represent a clean standalone JavaScript job. These results use the previous pinned compiler. The same comparison was
repeated on Rust 1.99 after the latest-stable policy changed, as recorded below.

## Rust 1.99 confirmation

Run `38333716822`
used the same production source and reversed-order design, changing only the
measurement workflow to install Rust 1.99.0 (LLVM 23.1.1). Its measurement commit
was `09492537c61143aa3e893d8c1d8fc4d9e8bfb486`.

| Workload                        | Runner A: debug 2 / 0     | Runner B: debug 2 / 0     |
| ------------------------------- | ------------------------- | ------------------------- |
| Clean CLI wall time             | 153.74 / 115.20 s         | 174.58 / 140.54 s         |
| CLI user + system CPU           | 373.56 / 272.60 s         | 455.58 / 355.56 s         |
| CLI peak RSS                    | 8,142,892 / 5,214,376 KiB | 7,720,372 / 5,447,676 KiB |
| Addon wall time after CLI build | 90.53 / 58.43 s           | 97.93 / 65.33 s           |
| Addon user + system CPU         | 162.49 / 98.18 s          | 189.58 / 121.46 s         |
| Addon peak RSS                  | 7,839,504 / 5,540,288 KiB | 7,992,332 / 5,614,572 KiB |

CLI size fell from 1,219,707,480 to 308,865,720 bytes; addon size from
1,163,613,904 to 288,184,704 bytes. Complete target-directory size fell from
6,968,360,260 to 2,465,067,906 bytes, identically on both runners. Version
outputs and async addon responses matched. Clean CLI builds were 34–39 seconds
faster; the dependency-warm addon rebuild was 32–33 seconds faster. These are
again two paired observations with the scope and limitations stated above.

## Native macOS timeout progress

[Saved hosted observations](../../test-cases/rust-validation/fixture/macos-native-20261112-timeouts.json)
record seven runs. Recent macOS runs exceeded both the former 15-minute build cap and
18-minute Rust cap. The Rust failure compiled its first test binary in 12 minutes
58 seconds, then continued passing snapshot tests until cancellation. It did not
stall between test binaries. The build failure remained in the native library
compile/link command when it was cancelled. Existing symbol-free development and
test profiles remain unchanged. The evidence does not establish a memory or
linker root cause, and no automatic retries are added.

| Run           | Build step | Platform Rust step | API step | Outcome                          |
| ------------- | ---------: | -----------------: | -------: | -------------------------------- |
| `43119502783` |      437 s |              792 s |    171 s | Green main                       |
| `43122608216` |      539 s |              712 s |    169 s | Green main                       |
| `43115102036` |      570 s |              777 s |    260 s | Passed tests; timing gate failed |
| `43119297972` |      586 s |            1,093 s |  Skipped | Rust timeout                     |
| `43122601344` |      416 s |            1,093 s |  Skipped | Rust timeout                     |
| `43121821452` |      337 s |              554 s |    433 s | API timeout                      |
| `43123720380` |      913 s |            Skipped |  Skipped | Build timeout                    |

These are step wall times, including cancellation grace for timed-out steps.
The first Rust test compilation took 465 and 527 seconds in the two green runs,
versus 778 seconds in `43122601344`. The green PostgreSQL snapshot groups took
166.57 and 183.33 seconds; the failed run spent over 229 seconds replaying
snapshots before cancellation, with more work still to run. The first test
harness compilation dominated the Rust step and grew by several minutes.
Precompilation separates that work while preserving serial snapshot execution.
Both green API runs and the
completed timing-gate failure ran 631 passing tests and two skipped tests; the
comparison does not show a test-count increase explaining the variation.

One API attempt reached 433 seconds without writing its JSON report; its
missing-report check failed. A different completed report identified a 6,368.8 ms passing test that
bundled seven production-export fixture scenarios. Those scenarios now register
individually, retaining each async CJS, ESM, batch, and CLI assertion. The
5,000 ms gate still fails Linux and macOS, Windows still reports threshold
warnings, and missing or malformed reports still fail everywhere. The larger
API step budget does not change any test deadline or the timing gate.

## Linux test step limits

A step limit exists to stop a hanging test, so it must not stop a slow runner
that is still passing tests. Each limit is at least 1.5 times the slowest run
observed. The JavaScript and Linux N-API test steps have seven minutes on pull
requests, in the merge queue and on main.

On 2026-12-24 both steps reached their former four-minute limit without a failed
test. N-API shard 2/2 passed all 525 tests in 241.71 seconds and was stopped
before it could exit (run `51594105661`, first attempt). JavaScript shard 1/2
was stopped while tests were still finishing, on a runner that had taken 168
seconds for checkout and setup (run `51580538010`). Both are censored outcomes.
In the last 30 successful main runs, the slowest N-API step took 180 seconds and
the slowest JavaScript step 113; in 30 pull request runs, the slowest completed
steps took 191 and 146 seconds. The pull request JavaScript job has 12 minutes,
so a runner with that setup time still gets the full step limit.

The same check over 30 pull request, 30 main and nine merge queue runs raised
three more limits: the integration coverage shards (slowest 421 seconds) to 11
minutes, the N-API crate tests (487 seconds) to 13, and the shadow test planner
(181 seconds) to five. The workspace cache restores keep three minutes although
the slowest took 168 seconds, because a stopped restore only makes the build
cold.

## Linux real-addon aggregate budget measurement

Main run `44093497081` (job 134076443238) on source `44ce3c4aec` recorded 895
passing tests in 24 files. Vitest reported
240.91 seconds, with 237.452 seconds summed across test bodies; no test reached
the enforced five-second threshold. The action step ran from 13:34:56 to
13:38:58 UTC and failed its four-minute bound. Its 242-second wrapper interval
includes cancellation grace and is a censored step outcome, not a successful
step budget. One umbrella file accounted for 167.621 seconds of test-body work.

A single local paired observation used those exact CI-produced debug CLI and
addon artifacts, Node 24.22.3, Linux x64, 24 available CPUs, and 32 GB RAM.
The serial command completed all 895 tests in 108.32 seconds wall time. The four
case-shard commands completed in 30.46, 34.59, 30.17, and 29.36 seconds,
including collection. They ran sequentially on this shared machine, with
serial files inside each shard. Their completed-test identities partitioned
the same 895 cases exactly once, with no failures or five-second breaches.
The longest observed isolated shard was 34.59 seconds; this is not a measured
hosted parallel-job elapsed time or a guaranteed tail bound. That change kept the
four-minute step bound and the timing threshold. Separate hosted jobs avoid competing
native thread pools while allowing the aggregate work to run concurrently.

Native-image loading was instrumented around Node's image-loader call in each
of the 24 fresh file-worker processes. Including additional child loads, 38
loads totaled 86.020 ms. In a separate 24-process probe, median/max native-image
load was 2.395/2.650 ms, JS facade load 6.795/9.725 ms, and the first async
analysis 14.830/17.556 ms. A second identical analysis took 11.552/15.725 ms.
Both analyses matched the saved `fixtures/napi/real-addon-dependencies` report.
These process-cold measurements did not flush the host page cache; the small
fixture probe diagnoses startup, not the cost of every parity scenario. Native
image loading is small compared with the accumulated analysis, CLI parity,
fixture handling, and assertions in the measured file bodies.

The per-file table separates observed test-body time from the local native
image load. A lazy native load may occur inside a test body, so the columns are
not disjoint phases and must not be added together.

<details>
<summary>Per-file observed timings</summary>

| File                                                   | Tests | CI body (s) | Local serial body (s) | Local worker native load (ms) |
| ------------------------------------------------------ | ----: | ----------: | --------------------: | ----------------------------: |
| `real-napi-api.test.js`                                |   552 |     167.621 |                72.948 |                         2.594 |
| `vitest-project-setups-api.test.js`                    |    69 |      16.772 |                 9.267 |                         2.979 |
| `postgres-expression-arbiter-api.test.js`              |    34 |      12.669 |                 4.860 |                         2.430 |
| `guarded-array-receiver-api.test.js`                   |    28 |       8.578 |                 3.148 |                         2.371 |
| `foreign-receiver-declaration-order-api.test.js`       |    23 |       8.457 |                 2.881 |                         2.523 |
| `preserved-provenance-api.test.js`                     |    34 |       6.769 |                 3.425 |                         2.418 |
| `sql-verdicts-api.test.js`                             |    42 |       4.939 |                 3.173 |                         2.263 |
| `forward-receiver-alias-api.test.js`                   |    12 |       4.676 |                 2.319 |                         2.605 |
| `unused-disable-directives-api.test.js`                |    12 |       1.640 |                 0.982 |                         2.453 |
| `postgres-procedural-loop-coverage-api.test.js`        |     8 |       0.847 |                 0.436 |                         2.379 |
| `local-action-checkout-api.test.js`                    |     6 |       0.709 |                 0.446 |                         2.314 |
| `postgres-source-api.test.js`                          |    36 |       0.644 |                 0.344 |                         2.389 |
| `namespace-types-api.test.js`                          |     2 |       0.569 |                 0.349 |                         2.593 |
| `compiled-api-runtime.test.js`                         |     7 |       0.497 |                 0.329 |                         2.254 |
| `type-import-order-api.test.js`                        |     1 |       0.419 |                 0.251 |                         2.383 |
| `annex-b-for-in-api.test.js`                           |     1 |       0.353 |                 0.211 |                         2.298 |
| `forbidden-dependencies-globs-api.test.js`             |     1 |       0.324 |                 0.193 |                         2.445 |
| `exported-value-receiver-api.test.js`                  |     3 |       0.304 |                 0.183 |                         2.421 |
| `lexical-member-replacement-api.test.js`               |     2 |       0.246 |                 0.161 |                         2.303 |
| `doc-consistency-api.test.js`                          |     2 |       0.194 |                 0.120 |                         2.448 |
| `planning-impact-cli.test.js`                          |    17 |       0.097 |                 0.057 |                         2.281 |
| `postgres-quantified-api.test.js`                      |     1 |       0.059 |                 0.030 |                         2.292 |
| `postgres-procedural-utility-completeness-api.test.js` |     1 |       0.039 |                 0.022 |                         2.434 |
| `postgres-procedural-occurrence-api.test.js`           |     1 |       0.032 |                 0.021 |                         2.382 |

</details>

Artifact provenance: addon SHA-256
`ffbecc83cd8db48240eaf0cc3499ee8a5580317de15083b15d1422d14dee6dcc`;
CLI SHA-256
`823c101f95f0a8bcdcc5266c14e9dbcf6e31a8356166e85064729e4ea2a9bd16`.
The local sample used the complete original Linux file inventory. Test setup,
artifact downloads, dependency installation, and producer compilation are
outside the measured commands. Coverage remains measured in CI.

### Verified Linux runtime transfer

PR run `44112883638` completed both artifact transfers and SHA checks in two
Linux shards, then kept the download action process alive until the three-minute
deadline. Transfer
completion took 7.29 and 9.38 seconds; idle time after the final success message
was 172.096 and 169.892 seconds. Successful siblings returned 18–32 ms after
that message. The logs establish a post-success process-lifecycle stall; they
do not identify the retained handle.

The Linux API consumer and AST analysis use the same bounded downloader as
the platform consumers.
AST analysis requests only the CLI artifact and preserves the producer run ID and
artifact digest checks without adding dependency installation. The Test CI CLI
producer optimizes `syn` 3 and `proc-macro2` in the dev profile using
[`ci-analysis-cli.toml`](../../.github/ci-analysis-cli.toml). Rust syntax
collection for test correspondence and the live-repository scan uses those
parsers. The CLI's workspace cache key includes the profile file so warm builds
can reuse the optimized dependencies. AST analysis consumes the CLI from this
producer.
The main branch quality job builds its own checkout CLI with the same profile
so its repository check gets the same parser optimizations.
The API consumer’s explicit CLI/addon names share the existing 110-second deadline across
metadata, transfer, checksum, and extraction; the workflow step remains bounded
at three minutes. Missing, expired, ambiguous, or invalid-digest artifacts fail
closed, and unsafe ZIP paths remain rejected. Per-artifact and cumulative phase
timings distinguish transfer work from process completion.

One local download of those exact failed-run artifacts completed successfully
in 20.647 seconds wall time: metadata 1.061 seconds, transfer 18.056 seconds,
checksum 0.060 seconds, and extraction 1.435 seconds (20.622 seconds measured
inside the helper). Both downloaded components passed CLI and async API smoke
checks. This is one local observation with the host and network limits stated
above, not a hosted tail estimate.

The PostgreSQL source-identity quality check filters tests at runtime, so that
filter alone does not bound Rust test compilation. It previously compiled and
ran all three unit-test slices (`0`, `1`, `2`) sequentially because the
`codebase::postgres::source::` tests spanned all three slices, spending ~15
minutes compiling unrelated test modules three times (e.g., main run
`45687283513`: 14m51s total, 8927 MiB peak `rustc` RSS, 340 runs covering 328
unique tests with 6 plain `cfg(test)` tests repeated across slices). It now
compiles `no-mistakes-postgres-sql` once with
`NM_POSTGRES_SQL_TEST_SHARD=postgres-source` (`cfg(nm_shard_postgres_source)`),
plus `NM_TEST_SHARD=postgres-source` for `standalone-shard-rustc.sh`, which
includes only the `source::`
unit-test modules and shared plain `cfg(test)` modules under the same
`--no-default-features` and `--features test-instrumentation` settings, 4096
codegen units, and zero debug info, without compiling `no-mistakes`. The job
retains its 30-minute step and 40-minute job bounds, and
`postgres-source-identities.test.mts` locks that every `source::` unit test in
`no-mistakes-postgres-sql` compiles into the `postgres-source` slice. Run
45000861345 exhausted the job bound while the original whole-crate
quality command was still active; its runner did not upload the step log. The
existing standalone memory measurements explain why compiling the entire test
harness is unsafe on the hosted runner. Resource samples continue to wrap this
command. No tests are dropped and failures are never retried. Shared
instrumentation helpers remain available independently of the selected test
slice.

JavaScript shards collect and upload LCOV on pull requests only. The patch job
requires successful shards and a fatal, nonempty artifact upload from each
shard. Shard test failures stay fatal on every event. An earlier best-effort
Codecov upload (run 45014849129 spent 236 seconds on it before the eight-minute
job was cancelled) was removed with Codecov.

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
The job downloads JavaScript shard LCOV files when JS shards run, scripts LCOV
from `quality-source`, and any required Windows and macOS LCOV exports from
`native-rust-tests`, `native-rust-tests-macos`, `native-api-tests`, and
`native-api-tests-macos`. On pull requests, the native Rust jobs instrument
`no-mistakes-invocation` during test precompilation while keeping main-branch
caches uninstrumented, and the native API jobs instrument only
`no-mistakes-napi` via `cargo rustc --features no-mistakes/default -- -C instrument-coverage`
after the shared CLI/addon build so `no-mistakes` matches the root build features and
is not rebuilt. Under `LLVM_PROFILE_FILE`,
the single-file platform API suite runs with `--pool=threads` so workers share
normal process exit and flush LLVM `.profraw` counters on Windows and macOS
rather than being terminated by `forks` cleanup. Native Rust and API jobs isolate
profiles per process with `%p-%m` (rather than a shared `%9m` merge pool) and
clear their `.profraw` output directories before execution so an instrumented
child killed by a signal or watchdog cannot corrupt another process's profile
file.
<!-- cspell:ignore profdata profraw -->

The scripts LCOV upload exposes its artifact ID to the patch gate. Once the
upload succeeds, patch coverage can report even if a later source policy step
fails. The required policy gate still rejects that failure. A missing upload ID,
failed download, or missing or empty scripts LCOV report still fails the patch
gate. The existing jobs and dependencies carry both results.

[`native-lcov.mts`](../../.github/scripts/native-lcov.mts) merges each job's
raw profile files with `llvm-profdata`, exports LCOV via `llvm-cov`, and
normalizes `SF:` paths to repo-relative POSIX paths. If an individual `.profraw`
file is corrupt while valid profiles remain, it warns (emitting a workflow
warning on GitHub Actions) and merges the valid profiles; if all profiles are
corrupt or no LCOV records remain under `sourcePrefix`, it fails closed and
names the corrupt files. When the selection includes
`no-mistakes`, the gate also requires the supplemental `tests-dir.lcov` export for
`crates/no-mistakes/src/tests/` from the same profile and binary inventory. It feeds those
reports into the rule and requires 90% coverage of changed, instrumented lines
across all scoped files together, using the default `aggregate: diff`. The
[gate config](../../.github/coverage-patch.yml) selects Rust production sources
(including `crates/no-mistakes/src/tests/`, while keeping nested `tests/`
subdirectories and test-only files out of scope, plus Windows-only and macOS
modules measured by the native jobs), the JavaScript sources covered by Vitest,
and the production `.github/scripts/**/*.cjs` CI scripts (excluding `*.test.cjs`
and `fixtures/**`). Missing LCOV for an in-scope file fails the patch check when any
changed line is executable (anchored on the first executable changed line), or
when the file cannot be analyzed (unsupported extension, unreadable, or
unparseable); changes that add only declarations (no executable lines) pass
without an LCOV record. The existing
`Tests with coverage` job requires the patch result on pull requests.
Test CI has no project-wide coverage gate.

Codecov was removed once this gate was established
([#5009](https://github.com/jongleberry/no-mistakes/issues/5009)); no `codecov/*`
status is posted or required.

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

It stays outside `tests-gate.needs`, does not run on `main` pushes or
`merge_group`, and does not change which `javascript-shards` or `rust-coverage-*`
tests execute. Each run writes `impacted-checks.json`, `vitest-plan.json`,
`shadow-plan-summary.json`, and `shadow-plan-summary.md` to the
`shadow-test-plan` artifact (14-day retention) and appends the summary to the job
summary so planner selections, fallback triggers, timings, and any planner errors
can be compared against the full CI run before switching JavaScript shard
selection onto the planner ([#5819](https://github.com/jongleberry/no-mistakes/issues/5819)).

## Checkout transfers

A checkout normally fetches its 45 MB in under 20 seconds, but a transfer can
also crawl. One merge queue fetch averaged about 150 KB/s and used the whole
five-minute step, which failed the shard and removed the pull request from the
queue. Workflows that run on `main` therefore set `GIT_HTTP_LOW_SPEED_LIMIT` and
`GIT_HTTP_LOW_SPEED_TIME`, so Git gives up on a fetch that stays below 300 KB/s
for 20 seconds and `actions/checkout` starts it again on a new connection. At
that rate the fetch would need more than two minutes, so a retry costs less than
waiting. A network that stays slower than this on all three attempts still
fails, and does so sooner than the step limit.

## Rust test bundle transfers

A stalled merge queue download can consume the entire job deadline. The
downloader suite uses real curl against a loopback server so it can distinguish
a stalled stream from a truncated response and verify that a retry starts
cleanly. A sandbox that denies local sockets prevents the server from starting
before curl can exercise any of those paths. The suite needs no GitHub access.
