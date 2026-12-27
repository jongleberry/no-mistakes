<!-- cspell:ignore Sigstore TLOG packument unpromoted ECONNRESET ECONNREFUSED ETIMEDOUT vouchington Zpublish codegen cdylib rlib LINKEDIT monomorphizations granit cssparser -->

# Release stages

User-visible changes and migration notes are on the
[releases page](https://github.com/jongleberry/no-mistakes/releases). Until a
release, each is in its pull request's description, and
[the release step](change-classes.md#release) writes the release text from them.

The manual `Release` workflow serializes both channels with the same concurrency
group. Both use npm trusted publishing through `release.yml`.

## ESLint plugin

Choose `eslint` and a patch, minor or major bump. The first release continues
from the last shared version, currently `v0.118.0`. Preparation compares the
files npm would pack and runtime metadata, including peer dependencies, with
the last tag. Test files and development dependency updates alone do not
qualify. The workflow checks formatting, lint, plugin tests and packing,
then checks shared disable syntax with the latest published CLI. It records
that CLI version in the GitHub release. No native build runs.

The plugin manifest and `.github/eslint-release.json` travel to `main` in
one atomic push with `eslint-plugin-no-mistakes-v<version>`. If publication
stops after that push, select `eslint` again and pass the number alone as
`resume_version`. The job checks and publishes that exact tag, skips an
existing npm version and keeps an existing GitHub release. A pre-split
version uses its shared tag and leaves native assets alone. To recover both
channels of a shared version, resume each separately.

The versions can differ. For rules newer than the CLI registry, use
`no-mistakes/future-plugin-rule` in disable comments. The CLI leaves
names in that namespace to the plugin, including possible misspellings,
except for known CLI-only rules. Bare unknown names remain errors. Older
CLIs without this support may require an upgrade.

## Rust and native packages

With `rust` (the default), the workflow prepares one versioned commit and source archive.
Validation and the four native CLI/addon builds start from that same source in
parallel. Each platform npm publish starts after validation and that target's
own build, so a finished Linux or Windows build does not wait for macOS. A
separate job uploads the GitHub release assets after validation and every build.

Cargo publication depends on validation, but does not consume native artifacts.
It therefore runs independently of the native builds and npm publication. It
retains the existing version-resume checks. Cargo's package verification runs
before it, in its own `Validate Cargo packages` job beside the Rust and
JavaScript suites; the `Validate` gate requires all three. The publish job
therefore invokes `cargo publish --locked --workspace --no-verify` against the
same release commit: verification is not repeated, while Cargo still packages
the workspace and uploads independent crates in dependency-order batches.
Before invoking Cargo, the publish helper reads the sparse index entry for each
publishable workspace crate and excludes versions already present there. A
rerun after a partial publish selects only the missing crates, and a fully
published version exits without an upload. The sparse index, rather than the
crates.io version API, is the state Cargo needs when resolving dependencies
between workspace crates.

The helper uses Cargo metadata to group crates whose normal and build
dependencies are already indexed. Development dependencies can point back
to a dependent, so they do not determine upload order. After each successful
batch with more work pending, the helper polls the sparse index for the
accepted versions before releasing the next batch. A slow index costs time
without forcing a manual rerun or a duplicate upload.

If Cargo itself times out waiting for the index, the helper also checks its
upload confirmations and timeout warning and checks missing versions again. Each
wait allows five minutes of backoff. Five consecutive publish attempts that
time out stop the release. A successful batch resets that counter. The
ten-minute publish step bounds all lookups, uploads and waits within the
fifteen-minute job. Upload conflicts and other publish errors stop immediately.

The root npm package waits until all four platform packages have been installed
and have loaded their addons. That keeps `latest` off a version whose platform
packages are unverified. The release requires all four root
verifications, Cargo and the GitHub release. If any channel fails after a
partial publication, resume the same tagged version.

## Consumer check

Pushes to `main` trigger the `Consumer check` workflow
(`.github/workflows/consumer-check.yml`), which checks the newest `main` tip
of each merge burst so regressions do not break the repositories that depend
on `no-mistakes`, replacing local pre-release validation. The consumer
repositories are listed in the
`CONSUMER_REPOS` repository variable, a JSON array of public `owner/repo`
strings, so the matrix list lives outside the workflow source; only
repository-specific preparation (currently `vouchington/vouchington`) names a
consumer in the workflow. An empty or malformed
variable, or a repository that is not public, fails the workflow instead of
passing with fewer consumers.

Each consumer log shows up to ten entries per diagnostic category, with
long entries truncated at 500 characters. The job uploads the complete JSON
report and any pinned comparison report as a `consumer-check-reports-*`
artifact for seven days, including on failure.

It builds the CLI once with the `consumer-check` Cargo profile, which the
build job defines through `CARGO_PROFILE_CONSUMER_CHECK_*` environment
variables: release settings with thin LTO and 16 code generation units. The unoptimized `dev`
profile made the largest consumer's check exceed its step timeout, and the
release profile's fat LTO did not finish in the build job's bound on a cold
cache. Setting the profile on the build job ensures the dependency cache action
(`consumer-check-v1`) hashes the same environment as the build. Workspace
crates compile in every run; the [cache budget](ci-builds.md#cache-budget) says why.
Only `main` pushes save the cache, so manual dispatches never overwrite or evict `main`.
Because the profile lives in the workflow, not `Cargo.toml`, any
`source_ref` builds with it. It checks every consumer in parallel, and reports
one summary status. Each run logs the consumer commit it checked. Pushes to
`main` share one concurrency group with `cancel-in-progress: false`: a started
run finishes, GitHub keeps only the newest pending run, and a burst of merges
checks the latest `main` tip instead of building every intermediate commit.
Manual dispatches use their own concurrency group so a dispatch never replaces a
pending push run. See the workflow file for the job layout.

The `check` job runs with Actions cache access disabled (`cache-mode: none`).
For the `vouchington/vouchington` leg, the job starts a PostgreSQL service
(other consumers receive an empty service image and run without a database),
installs catalog dependencies with `pnpm install --frozen-lockfile --ignore-scripts`
and `pnpm/setup` caching disabled, runs the backend PostgreSQL migrations, and
generates the PostgreSQL schema catalog with `pnpm run db:no-mistakes-catalog`
before invoking `no-mistakes check`.

When the only findings are stale baseline entries that can be removed, the
consumer leg passes and posts a notice in its job summary. The check log keeps
the findings. This lets consumers refresh their baselines after upgrading,
when their installed analyzer can reproduce the improvement.

For Vouchington's service SQL counts, the job also checks the same checkout
with the frozen install's CLI when catalog growth is the only remaining
failure. The pinned check must pass. The job uses distinct call spans to
explain the count increase because lines can move and newly resolved calls
can renumber later statements. Each extra count needs a call that
the installed CLI reports as unrecoverable and the candidate no longer
reports as unresolved. The job posts a notice to refresh the baseline after
upgrading. Shared growth, missing evidence, incomplete checks and other
failures still block the release.

A second job per consumer, `ESLint plugin`, checks `eslint-plugin-no-mistakes`
from the same commit. Setup resolves any requested source ref once so the CLI
and plugin jobs use the same SHA and run in parallel. Each plugin job checks out
the consumer's default branch and looks for
a regular lint configuration at the repository root that names
`eslint-plugin-no-mistakes` directly. Detection reads the root file; delegated
configurations must name the plugin in that file to qualify.
It checks Oxlint (`.oxlintrc.json`, `.oxlintrc.jsonc`, `oxlint.config.ts`, or
`oxlint.config.mts`) first, then an ESLint flat
configuration (`eslint.config.*`). Oxlint discovers nested configurations in
both passes. The job skips with a notice if a qualifying
configuration or supported lockfile is missing.
It packs the plugin from this commit, installs the consumer's dependencies with
its package manager and frozen lockfile (pnpm, npm, or Yarn), and runs the linter
with the consumer's released plugin. It then replaces the plugin with the
tarball and runs the same linter again. Both runs filter the linter's JSON to
`no-mistakes/*` diagnostics. The job fails if linter execution fails or the
candidate adds diagnostics by rule, file, and line. Diagnostics only in the
baseline appear as information. The comparison lives in
`.github/scripts/consumer-plugin-check.mts`. Install scripts and Actions cache access are disabled for the plugin job. A
Yarn 2 consumer is skipped because its package swap cannot disable builds. A
`source_ref` that predates that script also skips the plugin check, so a green
run for an older tag does not cover plugin diagnostics.

The consumers require `no-mistakes check` to pass before merging, so a red leg
means `main` has a regression a consumer would hit. The workflow is advisory:
it is not a required check and does not run on pull requests. A red run blocks
the next release and may come from any commit merged since the last green run;
fix `main` and confirm a green run before dispatching `Release`. The run must be for the commit `Release` publishes: dispatch from the
`main` tip whose run is green, and if `main` moves before preparation, wait for
the new tip's run. A `resume_version` dispatch publishes an older tag, so
confirm a green run for that tag first: dispatch `Consumer check` from `main`
with `source_ref` set to the tag. It builds and checks that source with the
current workflow, so it works for tags that predate the workflow. Reproduce a failure with the consumer SHA printed in the leg's log.

## Recover validation after preparation

Preparation can push the version commit and tag before validation fails. For
example, after the `0.109.73` validation failure in #3552, dispatch the corrected
workflow from fixed `main` with `resume_version: 0.109.73`. The prepare job
validates and archives the existing tag, without a new bump, commit, or tag.
Current workflow tooling and resource limits validate that original source.
Cargo builds the archives from the prepared tag before the workflow checks out
its own archive guard. This lets a guard fix validate an unchanged release.
Resumed tags that predate the guard still undergo Cargo verification and skip
the archive policy check.
A normal patch dispatch instead prepares the next patch version; it does not
repair the earlier release automatically. Do not move or delete the prepared tag.

The Rust parity suite runs from a separate validation-tools checkout without
installed JavaScript dependencies. PR CI replays the release workflow's actual
parity command from a historical source fixture with the same isolated layout
and rejects external package loads. YAML-dependent workflow assertions run in
the dedicated CI contract tests after dependency installation.

A rerun of the old failed run retains its original workflow implementation.
Recovery that needs a workflow fix therefore uses a new dispatch after the fix
lands. npm and Cargo publication retain their exact-version checks and skip
versions already published to those registries. A `resume_version` dispatch
rebuilds the native binaries and uploads the GitHub release assets with
`--clobber`, replacing existing assets. npm keeps the platform packages it
already published, so the GitHub release bytes and the npm package bytes can
differ for that version. No recovery dispatch is triggered automatically.

See [the Rust resource budget](ci-builds.md#release-rust-resource-budget) for the
compilation and test worker limits and memory-pressure diagnostics.

Native distributions use the optimized Cargo release profile. Windows uses
crate-local ThinLTO. On macOS and Linux the CLI uses cross-crate ThinLTO. The
N-API addon does not: it is built as `cdylib` and `rlib`, and Cargo passes no LTO
flag to such a crate. Giving the addon cross-crate ThinLTO was measured on x86_64
Linux and gained nothing measurable
([#8608](https://github.com/jongleberry/no-mistakes/issues/8608#issuecomment-7978275617)).
The workflow sets the profile overrides before restoring the target cache so Cargo
and the cache action use the same profile. Local `cargo build --release` uses the
manifest defaults. See [Windows release build timings](ci-builds.md#windows-release-build-timings)
for the measurement behind the Windows override.

Paired measurements at `6f9eb1dbc8` (#8002) compared fat LTO with one codegen
unit (`lto = true`, `codegen-units = 1`) against the shipped cross-crate
ThinLTO with 16 codegen units (`lto = thin`, `codegen-units = 16`). Fat LTO
took 3.16× the CLI build wall time (17m26s vs 5m32s on a 24-core Linux
workstation; +35% peak build RSS) and gave no meaningful runtime gain: 4 of 5
repository workloads (`check`, `tests plan cargo`, `importers`, `dependents`)
were within -1.7% to +0.3% wall time with overlapping ranges, and
`tests plan vitest` measured 8.4% slower (under a noisy load window, with no
gain in quiet rounds), so ThinLTO stays. Revisit this choice if future crate
splits break cross-crate ThinLTO inlining on a hot path (>5% regression on a
representative workload), or—since native Windows (`x86_64-pc-windows-msvc`)
runtime was not measured—if native Windows measurements are more than 5% slower
on a representative workload with `lto = false` than with `lto = thin` once
Windows release build time has headroom for `thin`.

The native jobs require the HTML report written by `cargo build --timings` and
upload it as `release-timings-<target>` when the artifact service is available.
The manual `Native build timings` workflow collects reports for macOS arm64 and
Linux x64 without preparing a version or publishing.

Paired measurements at `5bbbfa1ef8e` on macOS arm64 (`lto = thin`,
`codegen-units = 16`, 3 interleaved rounds across this repository) compared
`opt-level = 3` (`171.0 MB` CLI, 6m34s build) against keeping `opt-level = 3`
globally while setting `opt-level = "z"` on cold third-party crates (`merman-*`,
`hcl-*`, `granit-parser`, `clap_builder`, `apple-plist`, `spdx`, `jiff`,
`html5ever`, `cssparser`, `serde_yaml`, `toml*`, and the 13 non-Rust
`tree-sitter-*` C grammars) plus `-Wl,-exported_symbol,_main` on macOS to
prevent non-inlined monomorphizations from bloating the Mach-O export trie.
The cold-crate profile cut the CLI binary by 4.02 MB to `167.0 MB`
(`__TEXT,__text` `114.5 MB` -> `112.2 MB`, `__LINKEDIT` `3.31 MB` -> `1.70 MB`)
with zero meaningful runtime regression (`check` -1.0%, `tests plan vitest`
+0.2%, `dependents` +0.8%, `tests plan cargo` +1.0%, `importers` +1.9%). Global
`opt-level = "z"` with hot-crate `3` overrides cut the binary further (`106.1 MB`,
-38.0%) but slowed `check` (+11.5%) and `tests plan cargo` (+22.1%), so global
`opt-level = 3` stays.

## npm retry and backfill safety

Every npm channel uses the running workflow commit's publish and tarball
verification tooling, including when `resume_version` selects an older tag.
Platform publishers stage the built CLI and addon directly from their release
artifacts and run the package dry run without installing workspace dependencies.

Before each upload, the helper checks the exact version with
`npm view --prefer-online`. It also rechecks after a failed upload because
npm may have accepted the write before returning an error. A visible version
moves the job to tarball verification. If the version is still missing after
a timeout, the result is ambiguous and the helper may retry the upload.
Sigstore `TLOG_CREATE_ENTRY_ERROR`, rate limits, server errors, and transient
connection errors use the same bounded retry policy. Other lookup errors fail
closed before another upload.

After an accepted or skipped upload, the publisher checks npm's install
metadata and downloads the tarball to verify its checksum. The same deadline
covers metadata and blob propagation. A version-specific result from
`npm view` alone would leave the installer waiting for bytes, and polling it
first can hold up verification when the install metadata is already current.
Each platform's separate install-and-load job still has to succeed before
the root can publish.

### Staged publication recovery

npm can return a successful publish response before making the version
publicly available. The job proceeds directly to tarball verification.
If the tarball deadline expires, the job reports the most recent lookup or
checksum error and the same-tag recovery instruction. A publish error saying
`previously staged version` stops the job if the exact-version check still
returns no version.

On either error, inspect npm publication status and package settings, and retain
the registry response in the release logs. Check the exact version's metadata
with `npm view <package>@<version> version --json`. Do not repeatedly republish a
staged version or move dist-tags to hide the failure. Resolve the staging state
with npm support if necessary. Once `npm view` shows the version, re-run the
failed Publish job. The job skips the upload when the exact version is already visible and
still verifies its tarball. A re-run uses the
publish tooling from the release's workflow commit, so a tooling fix merged
later does not apply to it. If npm cannot recover that version, explicitly retire the partial
release before preparing a new version; already published immutable packages
cannot be overwritten. No release is triggered automatically by these checks.

The helper reads each package's current `dist-tags.latest` before publishing.
An older version uses `--tag backfill`; a stable version at least as new as the
current stable `latest` uses `--tag latest`. Prereleases, build metadata, or an
unrecognized latest version conservatively use `backfill`. Existing versions
never update dist-tags. The workflow's release concurrency group serializes its
publishes; an external publisher must coordinate separately to avoid racing the
registry read and write. Resume the original tag to repair a partial release;
this does not promote a backfill to latest.

## Timing evidence

In release run `48188207002` (version `0.109.134`), the former serial Cargo
publish loop spent 605.8 seconds from its first crate packaging line to the
last publish confirmation and timed out at its 600-second step bound. Summed
per-crate phases were 3.2 seconds of packaging, 569.2 seconds of verification
compilation, 13.5 seconds of uploads, and 14.8 seconds of sparse-index
confirmation waits. `no-mistakes` alone accounted for 281.9 seconds of
verification compilation. In the same run's `Validate Cargo packages` job,
`cargo publish --dry-run --locked --workspace` ran for 298.9 seconds because
multi-package verification reused the shared package target tree. The publish
job does not repeat that verification: the same prepared source had already
passed the verified workspace dry run required by the `Validate` gate.

In release run 38311606218 (since expired from GitHub Actions; release source `df841544b515984395cb5f349ae5fc5cb1f84d97`, version `0.87.3`),
validation finished at
21:58:18 UTC, the final native build at 22:07:00 UTC, and the Publish job ran
from 22:07:03 to 22:16:05 UTC. Its Cargo publishing step alone took 211 seconds
before any npm upload began. These are one-run observations, not tail bounds.

The independent Cargo job removes those 211 seconds, plus its Rust setup, from
the serial npm path. Replaying that run's observed durations predicts roughly
3.5 minutes less elapsed time because Cargo fits in the existing native-build
window. This is an estimate from the previous job graph, not a measured release
with the new graph; runner queues and registry propagation can change the gain.
No additional release is published merely to benchmark workflow changes.

In release run `38330395062`
(version `0.88.0`), Cargo publication took 209 seconds. Native builds and
validation were already parallel; both Linux builds and validation finished
within about one minute of each other. The platform npm publication stage then
took almost nine minutes, mostly waiting for registry propagation. All platform
packages were uploaded before those waits began, so parallelizing only the
waits would not remove the slowest package's availability deadline.

The root npm tarball became fetchable at 01:43:30 UTC, but the same job waited
until 01:46:54 UTC for the unrelated ESLint tarball before starting root
installation checks. The earlier independent ESLint publication moved that upload
and registry wait ahead of root publication. In the previous `0.87.3` run the gap was only ten
seconds. Publication now prioritizes peer availability: ESLint waits for root
verification. These historical observations do not establish the end-to-end
duration of the current release graph.

## Parallel validation

Rust and JavaScript validation consume the same prepared source archive in
independent jobs. The Rust job retains formatting, Rust linting, the full Rust suite
with PostgreSQL 18 fixtures. Cargo package verification runs in a separate
parallel job on a clean checkout with default Cargo parallelism, because it
verify-builds every published crate from scratch and used to exhaust a step
deadline behind the Rust job's single-worker cap. The Rust job still installs
and builds the JavaScript fixtures used by Rust tests. The JavaScript job retains
formatting, lint, spelling, Chromium browser tests, the full JavaScript test
suite, and npm package dry runs. Like CI, release runs `pnpm run test:ci --coverage.enabled=false` with
a five minute step deadline, followed by `pnpm run --if-present test:timeout-policy-browser`
under its own five minute deadline. Together these cover the full JavaScript
suite without adding the browser suites to the test step's deadline. Coverage
reporting and checks run only on pull requests, so release runs `test:ci` with
`--coverage.enabled=false`, which also skips any coverage floor a resumed older
tag's own Vitest config defines. A resumed
older tag whose manifest has no browser-test script skips only that absent
script. When the script exists, its test failures still fail validation.

The Rust execution budget is split into four steps of 15 minutes each: unit
targets (`--lib --bins`), then three integration phases for the PostgreSQL
suite, the rules suite, and every other integration target. All keep four test
threads, one Rayon worker, and the serial compiler setting. The full workspace
is built once first, and documentation tests keep their separate step.

The last phase is a remainder, not a list: each phase reads the target names
from the validated source's own Cargo metadata, so a new test target runs there
without a workflow change, and a resumed older tag is selected by what it
contains. A contract test requires the phases to cover every target name exactly
once and the two dedicated suites to keep their names. Unit execution resets a
job-local snapshot reference inventory, each integration phase appends to it,
and the last phase audits the whole inventory. A test failure or an orphan
snapshot still fails validation.

In release run `44170204235`,
workflow source `4122bc4fa5b81feb2ad4c935e3883c06e3987de3` validated prepared
version `0.109.76` (`780878045e4e369309b0817108d9d25c65379dcc`) on
`ubuntu-latest`, Rust 1.100.0, with those worker caps. The warmed Cargo invocation
took 0.63 seconds before execution; compilation had already completed in 822
seconds. Per-harness test results identify the serial execution cost:

| Target                                 |           Observed seconds |
| -------------------------------------- | -------------------------: |
| Library unit tests                     |                     398.40 |
| Binary unit tests                      |                      15.49 |
| PostgreSQL integration tests           |                     275.37 |
| Other completed integration harnesses  |                      50.39 |
| Rules integration harness              | At least 171.57; cancelled |
| Test plans, contracts, Windows harness |                Not started |

The combined step reached its 900-second deadline while tests were still
progressing. Logs span 912.52 seconds including cancellation grace. Unit targets
account for 413.89 seconds; integration execution is a censored lower bound of
497.63 seconds. The 61 periodic test resource samples show no OOM kills, at least
13,108 MiB available, and a largest sampled process RSS of 1,577 MiB. These
cancelled-run samples diagnose pressure; they do not establish a completed-run
memory maximum or a runtime p95. The split isolates the integration budget from
the already measured unit cost while retaining both worker caps and every test.
A completed local integration run at base source
`3c8cf3c97b2c39efec4c9deabdf8302abd64186c`, plus the CI contract edits in this
change, used four pinned CPUs with a four-CPU quota, four test threads, one Rayon worker,
real PostgreSQL 18, and a 12 GiB memory limit. All eight integration harnesses
completed: 2,263 tests passed in 226.96 seconds, with no filtered or
ignored cases. Peak memory for the entire cgroup was
1,772,384,256 bytes (1.65 GiB), with no OOM events. The
Windows-only harness has no cases on Linux. The source is newer than the hosted
tag and includes five additional PostgreSQL cases; hardware also differs.
This single completed local sample covers the previously unobserved tail but
does not establish a hosted runtime p95 or a guaranteed upper bound. See
[the local timing fixture](../../.github/scripts/fixtures/release-rust-local-timing.json)
for per-harness results and measurement limits.

Raw result lines, timestamps, provenance and censoring are saved in
[the release timing fixture](../../.github/scripts/fixtures/release-rust-timing.json).

Integration targets ran in one step until release run `51465959130` (prepared
version `0.117.0`), where it reached its 15-minute limit while tests were still
passing on a runner about 30% slower than usual. The step had taken 12.0 and
13.4 minutes in the two earlier releases. The longer deadline was not an option,
so the step was split in three. Each phase must use at most 60% of its limit at
the slow runner's speed:

| Phase      | Seconds on that runner | Share of 15 minutes |
| ---------- | ---------------------: | ------------------: |
| PostgreSQL |                    412 |                 46% |
| Rules      |            301 or more |                 33% |
| Rest       |       about 259 (part) |                 29% |

The rules suite was cut off with one test unreported, and the contract suite and
other crates were not reached, so those two rows are a lower bound and a partial
estimate. The release timing fixture records each number and its source.

The `Validate` join succeeds only when both jobs succeed. A failed, cancelled,
or skipped suite blocks all publication channels. Native compilation continues
to overlap validation. The Rust cache keeps its previous `validate` shared key
so splitting the job does not deliberately discard the existing dependency cache.

In release run `38330395062`, Chromium installation took 22 seconds and the
JavaScript tests took 79 seconds, in sequence with Rust validation. Moving these
and the smaller JavaScript checks to a concurrent runner removes about 101
seconds from that observed Rust validation path. This is a replay estimate:
native builds can remain the bottleneck, runner queues add overhead, and this
change does not establish a shorter end-to-end release on its own.

The isolated JavaScript job was exercised twice on `ubuntu-latest`, Node 24,
with source `bd1181f41583d83cca847110c8c073c54fe903b4` in
run `38338859408`.
Both jobs passed without any Rust toolchain or build, in 120 and 121 seconds
including setup and post steps. The configured suite passed 1,197 tests with 264
configured skips, and retained its coverage gates. Chromium installation took
20–23 seconds and the test steps took 76–79 seconds. The experiment used a
checkout of that source rather than the release archive; both production jobs
continue to use the same prepared archive.
