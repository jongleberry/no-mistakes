<!-- cspell:ignore Sigstore TLOG packument unpromoted ECONNRESET ECONNREFUSED ETIMEDOUT vouchington funraise Zpublish codegen cdylib rlib LINKEDIT monomorphizations granit cssparser -->

# Release stages

User-visible changes and migration notes are on the
[releases page](https://github.com/jongleberry/no-mistakes/releases). Until a
release, each is in its pull request's description, and
[the release step](change-classes.md#release) writes the release text from them.

The manual `Release` workflow serializes both channels with the same concurrency
group. Both use npm trusted publishing through `release.yml`.

## ESLint plugin

Choose `eslint` and a patch, minor or major bump. Preparation compares the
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

The helper uses Cargo metadata to group crates whose normal, build and
versioned development dependencies are already indexed. Cargo drops path-only
development dependencies when packaging. After each successful batch with
more work pending, the helper polls the sparse index for the accepted versions
before releasing the next batch.

A missing index entry counts as a new name. Five new names can go out at
once across batches, then one more every ten minutes. Existing names can
ship as soon as their dependencies are ready.

crates.io also limits updates to existing crates. A release of every workspace
crate can reach that limit before its last batch. When Cargo reports HTTP 429,
the helper waits until the registry's retry time. Without a usable hint it
waits ten minutes if the release includes new names, and one minute otherwise.
After a rate limit or Cargo index timeout it checks confirmed uploads and
refreshes pending versions before retrying. Each indexing wait allows five
minutes. Five consecutive failed attempts stop the release. A successful
batch resets that counter. Other publish errors stop immediately.

Eight new names need up to thirty minutes of planned waits. Rate waits
including retries are capped at forty minutes in total. The publish step
allows fifty minutes and the job allows sixty including setup. Resume the
same tagged version if the budget runs out.

The root npm package waits until all four platform packages have been installed
and have loaded their addons. That keeps `latest` off a version whose platform
packages are unverified. The release requires all four root
verifications, Cargo and the GitHub release. If any channel fails after a
partial publication, resume the same tagged version.

## Consumer check

Pushes to `main` trigger the `Consumer check` workflow
(`.github/workflows/consumer-check.yml`), which checks the newest `main` tip
of each merge burst so regressions do not break the repositories that depend
on `no-mistakes`, replacing local pre-release validation. The check and plugin
repositories are listed in the
`CONSUMER_REPOS` repository variable, a JSON array of public `owner/repo`
strings. An empty or malformed
variable, or a repository that is not public, fails the workflow instead of
passing with fewer consumers.

Each consumer log shows up to ten entries per diagnostic category, with
long entries truncated at 500 characters. The job uploads the complete JSON
report and any pinned comparison report as a `consumer-check-reports-*`
artifact for seven days, including on failure.

A new version can report correct findings that a consumer on the last release
cannot record yet. `.github/scripts/consumer-known-findings.json` lists those
findings by rule and hash, so the release that lets the consumer fix them is not
blocked. A finding keeps its identity when its line moves. A second finding in
the same place, a different lock or a higher unanalyzed count still fails.
Remove the list when the consumer upgrades.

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

A CLI release also requires a green `Consumer test plans` job. A clean
`check` can miss a planner regression that runs every test on an ordinary
change or drops a test the release selected. The job compares the candidate
and latest published CLI on the same Vouchington and funraise.me checkouts.
It disables the selection size threshold so large targeted plans stay distinct
from fallbacks. The reviewed cases in `.github/scripts/consumer-plans.json`
set the full-suite expectation independently of the release, which may itself
have regressed. Even when the release falls back, its named tests remain the
baseline. Each accepted loss needs a reason. Missing inputs and CLI failures
block release because they leave the comparison incomplete.

The consumers require `no-mistakes check` to pass before merging, so a red leg
means `main` has a regression a consumer would hit. The workflow is advisory:
it is not a required check and does not run on pull requests. A red run blocks
the next release and may come from any commit merged since the last green run;
fix `main` and confirm a green run before dispatching `Release`. The run must be for the commit `Release` publishes: dispatch from the
`main` tip whose run is green, and if `main` moves before preparation, wait for
the new tip's run. A `resume_version` dispatch publishes an older tag, so
confirm a green run for that tag first: dispatch `Consumer check` from `main`
with `source_ref` set to the tag. It builds and checks that source with the
current workflow. The plans job cannot check tags before `v0.120.0`, including
`v0.119.1`, because their CLI lacks `--full-suite-threshold off`. `v0.121.0` runs
but fails it, because it predates the fixes some cases cover. Reproduce a
failure with the consumer SHA printed in the leg's log.

### Outside project diagnostics

Only setup, the CLI build, and the consumer, plugin and test plan checks
decide the release gate. On pushes to `main`, a separate job compares the
same optimized CLI with the latest published Linux release on public source
archives. It runs alongside the blocking consumers. No outside result or
download failure blocks a release. Manual dispatches skip this comparison.

Downloads and commands share a 270-second limit across all projects. The
summary lists `problem` rows first and warns about each one. If the published
and candidate CLIs both time out, each gets its own `problem` row. Other
matching failures count as a `known failure`. A command that finished without
a comparison is `completed`. Commands that never started appear last as
`not run`. A change shows added and removed rows, including duplicates. An
unavailable comparison means the job could not prepare its inputs.
The `outside-project-reports` artifact
keeps the manifest and raw output for seven days. Within each repository
directory, the number after `main-` or `published-` is the zero-based command
index in the manifest.

To add a project or move a pin, edit
[`outside-projects.json`](../../.github/scripts/outside-projects.json) in a
pull request. Use a public repository and a full commit SHA. Check the saved
configuration, runner, changed file and any queue or route commands against
that revision. Use space-separated arguments without shell quoting. The
script writes the configuration as `.no-mistakes.yml` in a fresh archive
and appends `--root . --format json`. It never installs dependencies or runs
project scripts. Omit projects that need a build tool or exceed two minutes
per version. Each command has a 30-second limit.

On Linux x64 with Node 24, run
`node .github/scripts/outside-check.mts /path/to/candidate reports /path/to/published`
and review the timings and `reports/summary.md`. Omit the last argument to
download the latest release and verify its digest. To repeat one row, unpack
the pinned archive, save its `config` object as `.no-mistakes.yml` at the
root and run the displayed command there with each binary.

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

## Native release profiles

Native distributions use the optimized Cargo release profile. Windows uses
crate-local ThinLTO. On macOS and Linux the CLI uses cross-crate ThinLTO. The
N-API addon does not: it is built as `cdylib` and `rlib`, and Cargo passes no LTO
flag to such a crate. Giving the addon cross-crate ThinLTO was measured on x86_64
Linux and gained nothing measurable
([#8608](https://github.com/jongleberry/no-mistakes/issues/8608#issuecomment-7978275617)).
The workflow sets the profile overrides before restoring the target cache so Cargo
and the cache action use the same profile. Local `cargo build --release` uses the
manifest defaults. Windows sets [`CARGO_PROFILE_RELEASE_LTO=false`](https://doc.rust-lang.org/cargo/reference/profiles.html#lto)
to reduce cross-crate optimization work in the serial compiler units.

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


## Parallel validation

The [release workflow](../../.github/workflows/release.yml) validates Rust,
JavaScript and Cargo packages in parallel. Rust and JavaScript use the same
prepared archive. Cargo verifies the published crates on a clean checkout
with its own compiler budget.

`validate-js` gives `pnpm run test:ci --coverage.enabled=false` ten minutes
and `pnpm run --if-present test:timeout-policy-browser` five minutes.
The first command excludes browser cases and skips coverage gates on resumed
tags. The second skips older tags without the browser script. A failure in
an existing script still fails validation.

The Rust execution budget is split into six steps of 15 minutes each: unit
targets (`--lib --bins`), then five integration steps for PostgreSQL, rules,
two query shards and the remaining targets. The query suite took 630 seconds
of the 907-second remainder in run 53046448719. Matching and skipping the
same `cli_test_plan_` substring splits it into roughly 290 and 341 seconds. All keep four test
threads, one Rayon worker, and the serial compiler setting. The full workspace
is built once first, and documentation tests keep their separate step.

The last phase is a remainder, not a list: each phase reads the target names
from the validated source's own Cargo metadata, so a new test target runs there
without a workflow change, and a resumed older tag is selected by what it
contains. A contract test requires the phases to cover every target name exactly
once and the three dedicated suites to keep their names. Unit execution resets a
job-local snapshot reference inventory, each integration phase appends to it,
and the last phase audits the whole inventory. A test failure or an orphan
snapshot still fails validation.
