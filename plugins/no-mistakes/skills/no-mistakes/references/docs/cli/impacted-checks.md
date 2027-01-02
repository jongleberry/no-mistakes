# `no-mistakes impacted-checks`

A TypeScript call supplied by a configured auto-import declaration selects
the same Vitest checks as an explicit import. A missing or invalid sibling
declaration or a framework project whose root cannot be inferred adds a warning
while valid declarations still contribute edges.

For Jest and Vitest, check both the TypeScript `moduleSuffixes` target
and the plain file. Either can select the importing test even when ordinary
`dependents` only reports the import for the configured target.

Use `--full-warning-files` with the same inputs to expand the five-file
preview in JSON. The equivalent Node option is `fullWarningFiles: true`.
For a framework-specific explanation, use the runner named in the hint,
for example `no-mistakes tests plan php --base HEAD --changed-file composer.lock --format explain`.

Return the minimal set of local validation commands to run for a set of changed
files: test commands derived from the [`tests plan`](tests-plan.md) engine plus
generic checks (lint, typecheck, …) from the [`checks`](../configuration/checks.md)
config block.

Run each `command` in `cwd` relative to the repository root, defaulting to the
root when omitted. Keep `files` repository-relative. Identical argument lists
in different directories are separate checks.

When a test plan limit excludes eligible tests, each affected framework
reports its own `test-plan-group-truncated` warning. The warning's `file`
identifies the framework and zero-based group, such as `vitest.groups[0]`.
Equal counts across frameworks remain separate.

When MSBuild cannot evaluate a configured .NET project, or a configured .NET
project or imported MSBuild file is missing, unreadable or invalid,
`impacted-checks` preserves checks from readable projects and includes the
`dotnet-msbuild-fallback` entries in `warnings` (and prints them on `stderr` for
`--format paths`).

An `unknown-changed-file` warning names a changed file that is neither on disk
nor known to Git. `--format paths` prints it on `stderr`. See
[paths that do not exist](README.md#paths-that-do-not-exist).

For `unreadable-source` in `warnings`, fix the encoding or permissions of the
source or manifest in `file`, then run the command again. A test connected
through that file can be missing from `checks`. See
[source encodings](../../limits-and-fallbacks.md#source-encodings).

For `unreadable-markdown` in `warnings`, the Markdown page in `file` could not be
read, so its links are unknown and could lead to a changed file. The test commands
then include every test that depends on the page. Fix the page (restore it, make it
readable, or save it as UTF-8) to narrow the list again. `--format paths` prints
the warning on `stderr`.

For `playwright-project-missing` in `warnings`, a selected command targets an
explicit `tests.playwright.projects.<name>` mapping that is provably absent
from the target's own statically read Playwright runner config — or from every
statically read Playwright runner config when the target names none (including
a fully read config with no `projects` key). The command is kept unchanged.
Declare the project in the runner config, or remove or rename the mapping.
Partial or dynamic project lists (spreads, function calls, environment
conditions, or opaque names) and unread configs among the checked config(s)
emit no warning. The warning is advisory (printed on `stderr` for `--format
paths`), never triggers full-suite fallback, never marks coverage incomplete,
and never changes the exit code.

Generic checks are explicit: the command does not infer lint or formatting
commands from `package.json`, linter configuration, or CI workflows. A selected
test command does not imply that lint has been covered. Configure each local
validation command in `checks.commands`.

This repository configures Oxlint for package JavaScript/TypeScript (including
`.d.ts` declarations) and `vitest.config.js`, JavaScript formatting for package
files and `vitest.config.js`, and CSpell for its documented spelling scope.
Changes to the corresponding tool configuration, root package manifest, or
lockfile also select those checks. Commands use the same whole-project scripts
as CI, without appending changed paths; deleted files still select validation.
Rust source changes under `crates/no-mistakes/src/` select the focused
`cargo test --locked -p no-mistakes-core --lib architecture` command, including
source deletions and nested architecture tests. Root and crate Cargo manifests,
`Cargo.lock`, `rust-toolchain.toml`, and `.no-mistakes.yml` also select this
command. It runs once without appending changed paths and protects prepared
analysis ownership, canonical graph reuse, and source-session invariants.
Core integration source changes select the core Cargo package. Root Cargo
inputs and designated shared quality fixtures select workspace validation,
which covers the core package when both routes match.
These entries do not model every CI job.

```sh
no-mistakes impacted-checks src/api/handler.ts --format paths
no-mistakes impacted-checks --base origin/main --json
no-mistakes impacted-checks src/api/handler.ts --json --timings
no-mistakes impacted-checks src/api/handler.ts --generic-only --format json
no-mistakes impacted-checks src/api/handler.ts --environment pullRequest --format json
no-mistakes impacted-checks src/api/handler.ts --generic-only --skip-always --format json
no-mistakes impacted-checks --diagnose-empty --format human
```

## Options

| Flag | Description |
|------|-------------|
| `--root` | Project root directory (default: current directory). |
| `--config` | Path to config file. |
| `--tsconfig` | Path to tsconfig.json for alias resolution. |
| `--base` / `--head` | Git refs to diff for changed files. |
| `--changed-file` | Specific changed file (repeatable). |
| `--changed-files` | File listing changed files, one per line. |
| `--diff` | Unified diff file. |
| `--diff-stdin` | Read a unified diff from stdin. Conflicts with `--diff` and `--diff-command`. |
| `--diff-command` | Run a command and parse its stdout as a unified diff. |
| `--environment` | Test plan environment name from config (default: `pre-push`). |
| `--generic-only` | Return configured `checks.commands` entries only; skip test-framework discovery and selection. |
| `--skip-always` | Skip `always: true` entries from `checks.commands` so only diff-matched commands run. |
| `--format` | Output format: `json`, `md`, `yml`, `paths`, `human`. Omitted, human on a terminal and JSON otherwise. |
| `--json` | Shorthand for `--format json`. |
| `--timings` | Emit analysis phase durations to stderr. |
| `--verbose-timings` | Also emit deterministic one-pass work counters; implies timings. |
| `--diagnose-empty` | On a successful empty result, emit `note[<code>]: <message>` to stderr. |

Changed files may also be passed as positional arguments.

## How it works

- Changed files, repository files, parsed facts, and the dependency graph are
  prepared once per invocation and reused across the
  configured frameworks (`dotnet`, `vitest`, `jest`, `playwright`, `bun`, `node`,
  `swift`, `python`, `go`, `cargo`, `rails`, `php`, `java`, `kotlin`, `elixir`,
  and `dart`). Test
  checks are grouped per execution target `(runner, config, project, cwd, arguments)`:
  file-accepting runners (such as Vitest and Playwright) append every matched
  test file or selector argument once to that target's command, while
  target-scoped runners (`dotnet`, `swift`, `cargo`, `mvn`, `gradle`) emit one
  target command listing all matched test files in `files`. Single-file and
  isolated-interpreter runners such as PHP (`phpunit`) and Python (`pytest` /
  `unittest`) stay one invocation per file, and large file lists split into
  deterministic command-length batches (within OS limits such as Windows'
  command-line cap). Runner ownership is preserved, so a Vitest-owned
  `.test.*` path is never rewritten into a Playwright command merely because
  Playwright generic discovery could match its filename.
- Each `checks.commands` entry whose `include` globs match a changed file, or
  whose `entrypoints` paths or globs match or transitively depend on a changed
  file (excluding `vitest-setup`, `playwright-project-dependency`, and workflow edges), produces a `generic`
  check. When `entrypoints` are configured, `impacted-checks` lazily builds
  and reuses the session's canonical dependency graph only if a non-excluded
  changed file did not already match `include` or the `entrypoints` glob
  directly. `fileArgs: append` adds the matched files as
  trailing arguments; `fileArgs: none` runs the command once. A whole-project
  entry can list other whole-project check names in `supersedes`. When both
  entries are selected, only the superseding check is returned and its files include
  those from the covered check. Each covered name can have one superseding
  entry. A covered entry omits `supersedes`. An `always: true`
  command runs even when no files changed and must use `fileArgs: none` without
  `include`, `exclude`, or `entrypoints` globs.
- A changed Cargo file that belongs only to a benchmark target (`[[bench]]` or
  Cargo-discovered `benches/` without `test = true`) emits `cargo-bench-skipped`
  in `warnings` and does not force the Cargo test suite, including when it
  contains macros or file reads that cannot be judged. Matching `checks.commands` (for
  example `--all-targets` lint or build checks) still run. A test, library, binary, example or build script
  that reads or compiles the file keeps it in scope, even if the file was
  deleted. Benchmarks with `test = true` and workspaces with an unreadable
  manifest keep their existing behavior. A test, test helper, library or binary
  that cannot be parsed might read the benchmark, so it also keeps benchmark
  files in scope.
- Identical command arguments in the same working directory produce one check
  with the union of their files. An omitted `cwd` and `cwd: "."` both mean the repository root.
  The first configured entry that covers another selected check supplies the
  name. If a framework selected the same command, its kind remains `test`.
  Commands are sorted. If the test-plan engine triggers a fallback
  (such as a global config change, an unresolved Vitest setup/`extends`
  declaration, or a fallback Playwright matcher), `fallback_triggered` is set
  and human/Markdown output includes `note: test selection fallback triggered`.
  A fallback can be limited to affected projects.
- `impacted-checks` (and Node `impactedChecks()`) inherit
  [`testPlan.unresolvedConfig`](../configuration/test-plan.md#unresolved-runner-config)
  from configuration with no per-call override. When the changed files trigger
  a project-scoped unresolved runner-config fallback (such as Vitest
  setup/`extends` or Playwright `testMatch`/`testIgnore`), the default `warn`
  returns a report with `test-config-fallback` in `warnings` and
  `fallback_triggered: true`, and `error` exits non-zero (and `impactedChecks()`
  rejects) with the unresolved-config diagnostic. Unresolved Playwright project
  lists and [Vitest configs that are not fully read](../../tests.md#vitest-config-forms)
  trigger a config-wide fallback even when only unrelated files change, so
  configured `testPlan.unresolvedConfig: error` fails `impacted-checks` and
  `impactedChecks()` for any non-generic run until the config is
  statically readable (see the [Playwright migration examples](../configuration/test-plan.md#migrating-playwright-configs-for-static-project-selection)
  for computed root keys, opaque spreads, and conditional `use`/`name`/`testDir`
  or call expressions). Ordinary changes without an active fallback return a
  report under either policy.
  Pass `--generic-only` (`genericOnly: true`) to bypass test-framework planning
  and report only matching `checks.commands` entries. Pass `--environment`
  (`environment`) to select a `testPlan` environment other than `pre-push`, and
  pass `--skip-always` (`skipAlways: true`) to omit `always: true` whole-project
  checks when running fast diff-scoped hooks.

When a successful report contains no checks, JSON/YAML include an `empty_result`
object with a stable `code` (`no-changed-files` or `no-impacted-checks`) and
human-readable `message`. The field is omitted from reports with checks. The
CLI is silent by default; `--diagnose-empty` opts into the exact stderr note
`note[<code>]: <message>`. This never changes stdout or the exit status.

`--generic-only` still collects and normalizes changed files, while bypassing
all configured test frameworks. When no `checks.commands` entry configures
`entrypoints` (or no files changed), it also bypasses the test-plan finish
step. When `entrypoints` are configured, it runs that step during `prepare`
only if a changed file needs reverse traversal for some check: a file that is
excluded, or matched directly by `include` or an `entrypoints` glob, short-circuits
for that check. The graph is skipped only when every check short-circuits for
every changed file, so a file matching one check's `include` can still need
traversal for another check's `entrypoints`. Invalid inputs still fail early:
an invalid explicit `--tsconfig` or graph configuration errors with the same
message whether or not the graph is prepared. A framework-less run without `--generic-only` follows the
same rule. When the step runs, the shared request resolves `entrypoints`
against the canonical graph lazily. The report contains only `generic` checks
and sets `fallback_triggered: false`. Inspect `warnings` even when no checks
match. For `unconfigured-language`, add the project to the setting named in
the warning and rerun the query. With timings enabled, its
stable phases are `prepare`, `generic-checks` (which includes any lazy graph
build for `entrypoints`), and `total`.

`--timings` emits one deterministic diagnostics block after analysis. Stable
phase names include `prepare`,
`discover.<framework>`, `select.<framework>`, `generic-checks`, and `total`, plus
`graph` when dependency analysis is needed. Phase durations exclude nested work,
so the first selection phase does not double-count the lazy graph build.
Diagnostics go only to stderr, so stdout remains byte-compatible and safe to
parse or pipe. If a phase fails, stderr reports the phase and elapsed time before
the normal actionable error. See [Performance diagnostics](diagnostics.md) for
the shared stderr contract and verbose work counters.

`--diff`, `--diff-stdin`, and `--diff-command` match [`tests plan`](tests-plan.md):
supply a unified diff file, pipe a diff on stdin, or run a command whose stdout
is a unified diff. The three flags conflict with each other. An entrypoint
check can match a deleted file when it had priority over the import's
surviving target. Deleting a lower-priority fallback leaves the entrypoint
selection alone.

Known limitation: an explicit changed path that is a symlink is canonicalized to
its target before glob matching (the shared change-collection step resolves
existing paths for the dependency graph), so a `checks` glob written against the
symlink path may not match. Match against the resolved target path instead.

## Output

`paths` format prints each command joined by spaces, one per line. Treat the
output as shell-quoted text for a trusted runner; do not pass untrusted output
to `eval`. For a safe preview, print each command without executing it:

```sh
no-mistakes impacted-checks src/foo.ts --format paths | while IFS= read -r cmd; do
  printf '%s\n' "$cmd"
done
```

```json
{
  "changed_files": ["src/foo.ts"],
  "checks": [
    { "name": "eslint", "kind": "generic", "command": ["pnpm", "exec", "eslint", "src/foo.ts"], "files": ["src/foo.ts"] },
    { "name": "vitest", "kind": "test", "command": ["vitest", "--project", "unit", "src/foo.test.ts"], "files": ["src/foo.test.ts"] }
  ],
  "warnings": [],
  "fallback_triggered": false,
  "skills": [{ "name": "testing-rules", "files": ["src/foo.test.ts"] }]
}
```

### Rules skill pointers

When what changed matches a topic a bundled rules skill covers, the report names
that skill once, so an agent that did not load it can read the guidance before
it edits or fixes the failure. `--format human` and `md` print one line per
skill, after the commands, warnings, and fallback note:

```text
Rules skill for these changes: github-actions-rules — load it if you have it; otherwise run: no-mistakes skill github-actions-rules
```

`--format json`, `yml`, and the async `impactedChecks()` report add a top-level
`skills` array, sorted by name, such as
`[{ "name": "testing-rules", "files": ["src/foo.test.ts"] }]`. `files` lists the
report files that triggered the skill: changed files for a path signal, the
selected test files for a test framework. The field is omitted when no signal
applies, and every other field and line keeps its shape. `--format paths` prints
nothing new, and a report with no checks still prints a skill line when a
signal applies. Run `no-mistakes skill <name>` to read a skill.

A skill appears only from facts the run already has; there is no table from file
extension to topic:

| Skill | Signal |
|-------|--------|
| `testing-rules` | A Vitest, Jest, Swift, or .NET plan selected tests. |
| `playwright-rules` | A Playwright plan selected specs (`testing-rules` as well). |
| `github-actions-rules` | A changed YAML file directly inside a `ci.workflowDirs` directory (`.` is the repository root; subdirectories do not count), a changed file anywhere under `ci.actionDirs`, or a file the GitHub Actions rules scope (any `.yml` or `.yaml` file under `.github/workflows/`, or an `action.yml` or `action.yaml` under `.github/actions/`). |
| `dependency-rules` | A changed `package.json`, or `package-lock.json`, `npm-shrinkwrap.json`, `pnpm-lock.yaml`, `yarn.lock`, or `bun.lock`. The binary `bun.lockb` does not count. |
| `postgresql-rules` | A changed file matching a project's `postgres.sqlInclude`, under that project's `root`. |
| `queue-rules` | A changed file matching a project's `queues.enqueues` or `queues.workers`, under that project's `root`. |
| any `check` rule's skill | A generic check whose `name` is a `check` rule ID, such as `lockfile-allowlist`; the skill is the one `check` names for that rule. |

Other frameworks, languages, and topics have no signal and name no skill.

Run this example from the repository root with a trusted JSON report. It passes
argument vectors directly to each process.

```js
import { spawnSync } from "node:child_process";
import path from "node:path";

const root = process.cwd();

for (const check of report.checks) {
  const result = spawnSync(check.command[0], check.command.slice(1), {
    cwd: path.resolve(root, check.cwd ?? "."),
    stdio: "inherit",
  });
  if (result.status !== 0) process.exit(result.status ?? 1);
}
```

Node API: `impactedChecks(options)`. Pass `diffFile` for the CLI's `--diff` file
input or `diff` for inline unified diff content. Resolve a relative `diffFile`
from the Node process's current working directory. Choose at most one patch
source among `diff`, `diffFile`, `diffStdin: true`, and `diffCommand`. A `head`
revision requires `base`. In a partial Git clone, `--base` prints
`note: partial Git clone; Git may download missing objects from the remote` on
stderr without adding it to JSON `warnings`. Full clones and queries without
`--base` stay silent. Pass `timings: true` to receive ordered
`{ phase, duration_ms }` entries in the returned report; Node timing collection
does not write progress to stderr.
