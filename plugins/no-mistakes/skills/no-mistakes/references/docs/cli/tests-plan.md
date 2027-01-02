# `no-mistakes tests plan`

For Jest or Vitest, pass the file that changed even when TypeScript's
`moduleSuffixes` selects a different sibling. With `[".ios", ".native", ""]`,
`tests plan jest --changed-file src/Button.tsx` can select the same importing
test as a change to `src/Button.ios.tsx`. The same applies to directory
indexes. Other platform files require their own dependency.

Use `--full-warning-files` with the same inputs to expand the five-file
preview in JSON. The equivalent Node option is `fullWarningFiles: true`.
For a framework-specific explanation, use the runner named in the hint,
for example `no-mistakes tests plan php --base HEAD --changed-file composer.lock --format explain`.

An `incomplete-checkout` warning counts missing tracked JavaScript and
TypeScript sources in the plan's ordinary discovery scope. Python and Cargo
plans count missing tracked `.py` and `.rs` sources in their configured
packages respectively. The plan counts these files as skipped. An empty
selection can mean that Git left out a test or an intermediate import.

In project mode the warning covers project seeds and matching runner tests.
It can miss a shared module outside all project roots that only enters the
plan through imports. The count also omits files under built-in exclusions
such as `fixtures/` and build output, even with `filesystem.followBuildOutput`
enabled. Directory membership alone cannot establish which omitted files the
import graph would reach.

An empty named-framework plan carries `unconfigured-test-runner` when the
requested runner is not configured, another runner is, and planner discovery
finds no tests that runner could plan for any change. The warning names the
requested and configured runners. Configure the missing `tests.<runner>`
section (`tests.rust` for Cargo) or rerun with a configured runner. Paths and commands output print the
warning to stderr because those formats have no warning field.

For `playwright-project-missing` in `warnings`, a selected command targets an
explicit `tests.playwright.projects.<name>` mapping that is provably absent
from the target's own statically read Playwright runner config — or from every
statically read Playwright runner config when the target names none (including
a fully read config with no `projects` key). The command is kept unchanged.
Declare the project in the runner config, or remove or rename the mapping.
Partial or dynamic project lists (spreads, function calls, environment
conditions, or opaque names) and unread configs among the checked config(s)
emit no warning. The warning is advisory (printed on `stderr` for `--format
commands` and `--format paths`), never triggers full-suite fallback, never
marks coverage incomplete, never fails `--unresolved-config error`, and never
changes the exit code.

Run `git sparse-checkout disable` to restore the full tree. For paths marked
manually, inspect `git ls-files -t` for `S` entries. For each absent path,
run `git update-index --no-skip-worktree -- <path>` and `git restore -- <path>`.
Repeat the query. If a base commit is missing in a shallow clone,
run `git fetch --unshallow` and retry. In a partial Git clone, `--base` and
`--from-git-diff` print `note: partial Git clone; Git may download missing objects from the remote`
on stderr before running Git diff; the note is omitted from JSON `warnings` and
from full clones.

For configured Go and Rust roots, `omitted-server-route` names the file and
line of an unresolved registration. FastAPI uses `fastapi-route-unresolved`.
These warnings apply when a changed file or a file on a selected test's
path is the registration, an affected handler, or a possible client. A
matching HTTP method and path suffix can identify a possible client when
the prefix is unknown. A root route (`/`) under an unknown prefix cannot
identify its clients through this suffix match: `/v1` and `/v1/users` have
no suffix equal to the root pattern, so only the registration and handler
files carry the warning. For an unreadable FastAPI include target, possible
handlers belong to routers without a known include in the configured Python
package. For an unreadable Rocket list, they are unmounted attribute handlers
in the same Cargo target or its package library. This warning alone selects
no extra tests.

When a Fastify prefix hides a changed handler, the plan follows possible
links from configured clients so their tests remain eligible. The
`omitted-server-route` warning explains why the plan includes these links.

Use `--report-size-limit 500000` to bound a detailed report by UTF-16
units, including the final newline. The default is 536,870,888. See
[test planning](../../tests.md) for file thresholds and process limits.

Use `--format compact-json` for opt-in compact JSON v1 (`compactVersion: 1`),
which hoists repeated warning templates into a top-level `messages` map keyed
by warning `type`. Omitted or `--format json` output stays unchanged.

Keep a warning's inline `message` when present. Otherwise look up
`messages[warning.type]`, replace every `{file}` with the warning's `file`,
then replace every `line {line}` with `line <line>` when the row has a line number.
Saved compact JSON plans work with `tests comment` even for compacted full-suite
plans, and with Node `planJson`. Only `tests why`, `tests graph` and `tests audit`
require individual test details. Use `--include-comment` to embed Markdown in compact output.
The size limit counts the compact report including the escaped comment.

Select tests to run from changed files, diffs, configured environments, and
dependency graph analysis.

For Jest and Vitest, use `--full-suite-threshold off --report-size-limit off`
to inspect each `runner-config` reason. Its `changed_file` and first path entry
give the normalized config path relative to the root. A project list and a listed
config can each select the same test. The target's `config` keeps the
spelling needed by the runner command.

For Python route changes, inspect `selected_tests`, `warnings` and
`fallback_triggered` with `--format json`. A full-package fallback can
include a test with no HTTP edge. Check `python-http-unresolved` even
when a known branch of the same call selected the test. Keep the URL
assignment visible in the calling function or a module constant.
When debugging a relative URL, check each possible client base, including
a previous binding that can survive a suppressed exception in `with`.
For a call after `finally`, trace the paths that continue past the block.

For a changed `use.storageState` file, run `tests plan playwright --changed-file
auth/state.json` from the runner working directory. The reason has
`via: ["playwright-storage-state"]` and the targets identify affected projects.
Generic `tests plan` and `tests impact` report proven reads through `resource`
edges. They retain possible readers with `playwright-storage-state` when a
spread could hide a written path or the test directory is uncertain. Graph
queries only expose proven reads.

For a changed config, `globalSetup`, `globalTeardown` or hook dependency,
look for a low-confidence `playwright-setup` step in plan and impact reasons.
It identifies a possible consumer when the matcher or directory is uncertain.

Run `tests plan playwright --changed-file e2e/login.setup.ts` to include
projects that depend on the changed setup project in the same config.
In plan or impact reasons, `playwright-project-dependency` marks a confirmed
dependency. A low-confidence `possible-playwright-project-dependency`
marks a candidate without a proven graph edge. A project with
`{ name: "seed", ...shared(), testDir: "e2e" }` keeps `seed` for targeted
triggers and `--project seed`. Put the literal name after the spread to
make the dependency name unambiguous.

```sh
no-mistakes tests plan vitest --base origin/main --format json
no-mistakes tests plan vitest --from-git-diff origin/main...HEAD --format json
no-mistakes tests plan playwright --changed-file web/app/users/page.tsx --format paths
no-mistakes tests plan dotnet --changed-file dotnet-clients/src/App/FeedService.cs --format paths
no-mistakes tests plan vitest --changed-file web/app/users/users.test.ts --format commands
no-mistakes tests plan swift --changed-file backend/api/feeds.mts --format paths
no-mistakes tests plan python --changed-file app/users.py --format paths
no-mistakes tests plan go --changed-file pkg/ping.go --format commands
no-mistakes tests plan go --changed-file store/queries/Get.sql --format paths
no-mistakes tests plan cargo --changed-file app/src/lib.rs --format commands
no-mistakes tests plan rails --changed-file app/models/user.rb --format paths
no-mistakes tests plan php --changed-file app/Http/Controllers/UserController.php --format commands
no-mistakes tests plan java --changed-file src/main/java/com/example/User.java --format commands
no-mistakes tests plan kotlin --changed-file src/main/kotlin/com/example/User.kt --format commands
no-mistakes tests plan elixir --changed-file lib/my_app/user.ex --format commands
no-mistakes tests plan dart --changed-file lib/user.dart --format commands
no-mistakes tests plan jest --changed-file src/value.ts --format commands
```

Use this for agent test selection before running expensive suites. Inputs can
come from `--base/--head`, `--from-git-diff`, `--changed-file`,
`--changed-files`, `--diff`, `--diff-stdin`, `--diff-command`, or repeatable
`--entrypoint`. Generic plans require `--symbols` for `file#export`. Named
framework plans warn and skip symbol traversal with or without that flag. Use
`tests impact --symbols` when the entrypoint itself must be a symbol node.

`--from-git-diff <base...head>` is single-argument sugar over `--base`/`--head`
(conflicts with both): it parses a three-dot refspec and runs the identical
`git diff <base>...<head>` lookup. A bare base or a trailing `<base>...` both
default head to `HEAD`. Two-dot refspecs (`<base>..<head>`) are rejected —
`git diff` gives `..` and `...` different comparison bases, so accepting `..`
here would silently desugar to a different diff than the equivalent
`--base`/`--head` flags.

`--base`/`--head` and `--from-git-diff` stream the full unified diff (not just
file names) into the same parser `--diff-stdin` uses, so revision-backed plans
carry identical hunks, rename/delete facts, and selector/route/queue/HTTP
coverage hints (Playwright plans only) as an inline diff — memory is bounded
regardless of patch size. If Git cannot resolve the request, the command
exits nonzero with a stable diagnostic code in stderr rather than silently
returning an empty plan:

- `git-not-a-repository` — `--root` is not inside a Git repository.
- `git-merge-base-unavailable` — `--base`/`--head` (or the equivalent
  refspec) does not resolve to a commit.
- `git-shallow-history` — both refs resolve, but the merge base was cut by a
  shallow fetch (common in CI checkouts); fetch more history
  (`git fetch --unshallow` or a deeper `--depth`).
- `git-exit-failure` — Git failed for another reason; see the embedded stderr.
- `git-malformed-output` — a diff line exceeded the internal pathological-line
  bound, or Git returned a malformed/non-UTF-8 quoted path.

Node's `testsPlan()` rejects with the same stable code and message instead of
resolving to an empty plan.

JSON plans from the CLI keep snake_case keys. The Node `testsPlan()` /
`testsImpact()` APIs return camelCase only (`changedFiles`, `selectedTests`,
`executionTargets`, `fallbackTriggered`). `executionTargets` is the CI
contract: tests grouped by runner, config, project, and optional path-prefix
`name` (Swift packages). For configured framework plans, `--include-glob` /
`includeGlob` on `testsPlan()` scopes discovered tests before planning: limits,
fallback selection, group `remaining` counts, and execution targets all
describe only matching tests.

JSON plans include `changed_files`, the sorted, deduplicated, root-relative
inventory prepared by that invocation. It is present even when no tests are
selected and retains deleted paths plus both sides of detected renames and
copies.

## Unaccounted changes

Use `--full-suite-threshold off --report-size-limit off` or
`fullSuiteThreshold: "off", reportSizeLimit: "off"` to check for unaccounted
changes. A compacted full-suite recommendation omits
`unaccounted_changed_files` because it lacks the complete set of reasons. A
selection that already exceeds the file threshold skips unaccounted accounting,
so the plan can lack the `runner-environment-unaccounted`,
`typescript-config-unaccounted` and `unaccounted-change` warnings produced by
that step. Warnings produced while analyzing the input, such as .NET copied-file
warnings, remain after file-threshold compaction. Report-size compaction removes
all three warning types. An absent field on such a plan cannot establish that
all changes are covered.

A test can read a resource from disk without a dependency edge. For example,
changing both a class and a XAML page can select the class test while missing
the test that reads the page. In detailed plans, `unaccounted_changed_files`
lists each changed path that is neither a selected test nor the
`changed_file` of a selected test’s reason. The comparison uses the selection
after limits and filters. A manual symlink keeps its supplied inventory path,
but a selected test or reason for its resolved target also accounts for it.
The plan omits the field when every path is accounted for.
Explain and Markdown output warn about these paths. Paths and commands stay
machine-readable.

By default the gap leaves selection unchanged. An environment can opt into
[fallback](../configuration/test-plan.md#unaccounted-changes). The original
gaps remain visible so callers can tell why selection expanded. Playwright
matcher validation covers projects added by this fallback.

`tests plan dotnet` without `--direct-test-owner` and `impacted-checks`
emit the `unaccounted-change` warning for copied files and embedded resources. For `EmbeddedResource Include`, the assembly contains the input
even without `CopyToOutputDirectory`.

For SDK projects, pass default `.resx` inputs directly,
including deletions, satellite files and files with only `Update` metadata.
Check the project and inherited `Directory.Build.props` for disabled
`EnableDefaultItems` or `EnableDefaultEmbeddedResourceItems`, and check
`DefaultItemExcludes` and `EmbeddedResource Remove`. Check the import order.
A removal in `Directory.Build.targets` applies after the default glob,
whereas `Directory.Build.props` typically runs before it. Each project applies
its own glob, excluding its own `bin`, `obj` and hidden folders. A parent
project can embed a nested project's resource too.

A literal or wildcard `Include` or `Update` on `None`, `Content`, or
`EmbeddedResource` with `CopyToOutputDirectory` as an attribute or child
element selects the project’s tests through dependencies. A linked item uses
its `Include` source path, and `Exclude` on that `Include` removes matching
inputs. Pass the deleted source path even if the wildcard no longer matches
any files. Run that suite because individual readers are unknown. MSBuild
expressions in copy paths are not expanded; check them separately.

Detailed plans highlight high-impact unaccounted changes when fallback for
unaccounted changes is disabled and `--direct-test-owner` is not set.

- Rails selects the owning app’s tests for any file under `app/views` and
  for Ruby files under `app/helpers`, including when a direct test matches.
- `unaccounted-change` in a Rails plan names a `Gemfile.lock` or `.gemspec`
  that no selected test accounts for. A changed gem may expose a different
  name to `require`. Run the affected suite or enable
  `unaccountedChangedFilesFallback`.
- `runner-environment-unaccounted` — Vitest and Bun plans warn when a root
  `.env`, `.env.local`, `.env.test`, or `.env.test.local` file is unaccounted.
  Run the affected suite or enable `unaccountedChangedFilesFallback`.
- `typescript-config-unaccounted` covers JavaScript, TypeScript, and
  all-framework plans when no test accounts for a catalog config, including
  inherited files such as `tsconfig.base`. Outside the catalog, existing and
  deleted files named `tsconfig.json`, `jsconfig.json`, `tsconfig.*.json`, or
  `jsconfig.*.json` are covered too.
  Other deleted `.json` files need a `compilerOptions`, `typeAcquisition`, or
  `watchOptions` object or a nonempty `references` array with a string `path`
  in every entry in the diff or base revision. Inheritance alone does not
  identify a deleted file. Paths confirmed absent at the base are skipped.
  Fallback and `--direct-test-owner` suppress the warning. Run the affected
  suite or enable `unaccountedChangedFilesFallback`.

## Group limits

Across all frameworks, a group that loses eligible tests to a group or plan
limit reports `truncated: true`, `selected_count` and `candidate_count`.
For example, a dependencies group capped at one of two eligible tests reports
counts of 1 and 2. These counts describe the selection at the limit, before
later narrowing. Tests already picked by earlier groups are excluded. A later
group may still pick an omitted test. The group's `remaining` counts all
unselected tests in the inventory, including unrelated tests.

JSON warnings, explain output and Markdown identify each such group with
`test-plan-group-truncated`. The warning's `file` identifies the framework
and zero-based group, such as `dotnet.groups[0]`, so `impacted-checks`
retains warnings from different frameworks even when their counts match.
An exhausted plan budget can select zero of a
nonempty group. An exact fit or an empty group omits the three fields and
produces no truncation warning. Truncation alone leaves `fallback_triggered`
unchanged, so CI can decide whether to run a wider suite.

## Planner scope and inventory

When `projects` are declared in `.no-mistakes.yml`, `tests plan` bounds its
graph to those configured project scopes instead of parsing every tracked file in
the repository. The planner seeds its graph from:

- `projects.<name>.{root, include, exclude}` — non-skipped files matching each
  declared project. In a Playwright plan, a `type: server` project that declares
  `routes` instead contributes only the files matched by those route globs or by
  a backend route glob active in the planned graph; their static import closure
  is still included. An HTTP backend glob is active only when backend prefixes
  activate HTTP edge construction, while a `route-consistency` backend glob is
  active independently because route references still use it. When a
  project declares a non-empty `include` that matches no files, `tests plan`
  keeps the graph bounded and emits a `project-include-empty` warning instead of
  falling back to the full repository.
- Active runner test discovery — tests discovered from `tests.<framework>.*`
  and runner configs (`vitest.config.*`, `playwright.config.*`, `jest.config.*`,
  `tests.dotnet`, `tests.swift`, `tests.rust`, and language test config), bounded
  by `testPlan.<framework>.environments.<env>.{include, exclude}` and
  `--include-glob`.
- Vitest `setupFiles` and `globalSetup` modules plus explicit framework-scope
  roots (`tests.playwright.{frontendRoot, selectorRoots, routeCoverageSources}`,
  `tests.dotnet.{projects, solutions}`, `tests.swift.packages`,
  `tests.rust.packages`, and language package/module roots).
- Static import closure — files outside `projects` reached by static imports,
  re-exports, `require(...)`, or `vi.importActual`/`vi.importMock` from the seed
  files are followed transitively without pulling in unreferenced siblings.
- Explicit `--changed-file` / `--changed-files` / `--entrypoint` inputs (unless
  excluded by `filesystem.skipDirectories`). In a Playwright plan, changed files
  inside a `type: server` project that declares `routes` do not seed the graph
  directly when they are indexable TypeScript/JavaScript sources unless they
  match a route glob or an active backend route glob. Other server
  sources are present only when the route import closure reaches them. An
  explicitly named route file still seeds the graph when repository discovery
  ignores it. Explicit entrypoints still seed the graph.

`filesystem.skipDirectories` accepts both directory names (e.g. `archive`) and
repository-relative directory paths (e.g. `api/migrations`), removing matching
directories from discovery, resource targets, and the planner graph. When no
`projects` are declared, `tests plan` uses the non-skipped repository discovery
universe (`scope: "repository"`).

CI directories (`ci.workflowDirs` and `ci.actionDirs`, such as
`.github/workflows` and `.github/actions`) follow the same project-scope
boundary: when `projects` are declared, workflow and local-action files enter
the planner graph only if covered by a configured project or supplied as an
explicit input. When a valid dependency baseline is available, each untraced
changed JS/TS dependency in `package.json` or a lockfile (excluding pnpm
transitive packages already covered through a direct importer probe) emits its
own `package-dependency-untraceable` warning; Swift and .NET dependency changes
emit `swift-dependency-untraceable` and `dotnet-dependency-untraceable`, and
missing baselines are reported via `incomplete`.

JSON plans include `inventory` (optional on saved legacy plans) so consumers can
verify what the planner analyzed without inspecting `--verbose-timings`:

- `scope`: `"projects"` or `"repository"`
- `total_files`: total files included in the planner universe
- `skipped_files` counts discovered files excluded by `filesystem.skipDirectories`
  plus missing tracked sources counted by `incomplete-checkout`.
- `sources`: disjoint per-source counts (`repository`, `projects`, `runner_tests`,
  `runner_setups`, `framework_scope`, `imports`, `explicit_inputs`)
- `projects`: per-project `{ name, files }` counts of non-skipped files matching
  the configured project scope (present when `projects` are configured). For a
  route-scoped server project, `sources.projects` counts only the route files
  used as graph seeds, while this row still describes the configured scope.

`--format explain` renders the same `Inventory (<scope>): <N> file(s) (...)`
summary line.

Manual `--changed-file` and `--changed-files` entries must remain within
`--root`, both lexically and after resolving an existing symlink. A symlink to
an in-root target keeps its lexical path in `changed_files`, while dependency
analysis follows the resolved target. An `unknown-changed-file` warning names an
entry that is neither on disk nor known to Git. `--format paths` and
`--format commands` print it on `stderr`. See
[paths that do not exist](README.md#paths-that-do-not-exist).

Key options: `--root`, `--config`, `--tsconfig`, `--environment`
(default `pre-push`), `--limit-percent`, `--limit-files`,
`--global-config-fallback`, `--include-comment`, `--include-glob`,
`--symbols`, `--format`, and `--json`. Omitted `--format` defaults to `json`.

## Dependency manifests and lockfiles

A changed package reaches every file that imports it, by name or by subpath.
A bump of `zod` selects tests behind `zod/v4`, and not tests behind `zod-extra`.

A pnpm peer suffix can change while the package carrying it stays the same.
For example, when `adapter@1.0.0(types@1.0.0)` becomes
`adapter@1.0.0(types@1.0.1)` and a workspace directly resolves either
version of `types`, the plan follows imports of `types`. Tests that reach
`types` only through `adapter` stay out of the plan. An unchanged
`(patch_hash=…)` preserves this behavior.

A suffix edit alone can disagree with the snapshot. If only one top-level
peer version changes in the suffix and both snapshots still pin that peer
to the same resolution, the plan keeps the carrying package's importers.
The edit gives no reason to select independent users of the unchanged peer
or aliases for other versions of the carrying package.

If no workspace directly resolves either version, pnpm may have installed
the peer automatically. In the `1.0.0` to `1.0.1` example, a workspace
pinned to `types@2` matches neither version.
The plan keeps tests that import `adapter` so the change remains traceable.
A change to the adapter version, patch hash, integrity, or an ordinary
dependency also reaches its importers.

### When a peer has no source import

Suppose the root already declares `types@2` and the same adapter changes
from `types@1` to `types@2`. A test importing only the adapter used to run.
Now the plan follows the declared peer. If no configured test imports it,
the plan selects no tests and reports `package-dependency-untraceable`.
With global fallback enabled, the warning remains and the full suite runs.
The adapter test then runs because of fallback, even though it imports
only the unchanged adapter.

An ordinary transitive bump has a different result. When `parent` changes
its dependency from `leaf@1.0.0` to `leaf@1.0.1`, the app's parent import
and its direct import of the hoisted leaf both count. The optional search
for hoisted imports excludes a sibling that directly pins `leaf@2.0.0`.
See the [saved pnpm comparisons](../../pnpm-plan-examples.md).

### Dependency baselines

Pass `--base <pre-change revision>` when the changed files include a package
manifest or lockfile (`package.json`, `pnpm-lock.yaml`, `package-lock.json`,
`yarn.lock`, `bun.lock`, and the other supported dependency inputs). Without
that baseline, the classifiers do not invent the previous versions. They keep
the existing `package-manifest-no-baseline`, `lockfile-no-baseline`,
`dotnet-dependency-no-baseline`, `swift-manifest-no-baseline`, and
`swift-resolved-no-baseline` warnings and add one structured marker.
`.csproj`, `Directory.Packages.props`, NuGet lockfiles, `Package.swift`, and
`Package.resolved` are different files with the same missing baseline, so they
use `dependency-baseline-missing` rather than a second kind.
`fallback_triggered: true` is not completeness: a scoped Vitest setup fallback
can still select only its owning project. Diff-only mode, an explicit diff without `--head`, also needs `--head` before
targeted comparison can read the new manifest, lockfile, or Swift or .NET
dependency file. When `--base` (and `--head`, when comparing revisions) resolves
to a valid commit, a newly added or deleted workspace `package.json` compares
against an empty manifest `{}` rather than emitting
`package-manifest-no-baseline`. Explicit JSON readers of `package.json` can
still select tests without a baseline. Supply `--base` to cover version changes too.

```json
"incomplete": [
  {
    "kind": "dependency-baseline-missing",
    "files": ["package.json", "pnpm-lock.yaml", "tooling/package.json"]
  }
]
```

`--format explain` and markdown output print the same marker and the
`--base` requirement. The Node `testsPlan()` field is `incomplete`
(`TestPlanIncompleteness`); the name is already camelCase.

Example: a pnpm workspace changes only the root manifest, `tooling/package.json`,
and `pnpm-lock.yaml`, bumping the fake package `fixture-analyzer`. No source
file changes. The `app` Vitest project has a dynamic `setupFiles` value. A
separate `tooling` project has `tooling/direct.test.ts` importing
`fixture-analyzer` directly and `tooling/indirect.test.ts` importing it
through `tooling/helper.ts`.

```sh
no-mistakes tests plan vitest \
  --changed-file package.json \
  --changed-file tooling/package.json \
  --changed-file pnpm-lock.yaml \
  --format json
```

That plan reports `incomplete` for those three files, keeps the setup
fallback (`selected owning project tests`, here `app/app.test.ts`), and does
not select the tooling importers. The same arguments with
`--base <pre-change revision>` — the committed tree before the version bump —
omit the marker and select both tooling tests. The direct reason is
`fixture-analyzer` → `tooling/direct.test.ts`. The transitive reason is
`fixture-analyzer` → `tooling/helper.ts` → `tooling/indirect.test.ts`. The
setup fallback can remain; it does not replace the baseline comparison.

Do not infer a base from a branch name. A missing baseline does not select
the full suite. Full-suite selection stays an explicit
`--global-config-fallback` opt-in.

`--format explain` renders a deterministic, human-readable plan: the normalized
changed-file inventory (including files that selected no tests), selected test
confidence, edge kinds, edge provenance when available, fallback state, and
warnings. Self-selected tests are rendered as node provenance rather than a
dangling edge. Use JSON when another program needs the same structured fields.

## Fallback from an unresolved runner config

When an unresolved Vitest setup or config `extends` declaration causes a
fallback, or the plan selects tests using fallback Playwright matchers, the
planner prints a warning to stderr. The warning names the file, line, and
expression and suggests a static rewrite. JSON on stdout retains its existing
schema, includes a `test-config-fallback` entry in `warnings`, and sets
`fallback_triggered: true` with the corresponding `fallback_reason` (for
Playwright matcher fallbacks,
`"Playwright test matchers could not be resolved statically"`). Under the
default `warn` policy, downstream consumers that read `fallback_triggered`
(such as [`impacted-checks`](impacted-checks.md) and `tests comment`) reflect
that fallback state. `--format explain` shows the same diagnostic in the plan.
Playwright plans reject an effective `testDir` getter, setter, or method even
in an environment that runs all tests. That environment still needs a known
directory to assign tests to each project. Vitest filename fallback still
reserves specs in sibling Playwright projects with known directories.
When every project supplies its own directory, an unused root getter
does not block the plan. A default project still needs the root directory.

An unresolved project `testDir` such as `getDirectory()` also causes exit 2.
Spreading unknown options after a dynamic project or inherited root directory
does not clear this error. Supply a literal directory after the spread.

Playwright matcher warnings apply to the projects that own the selected tests,
including when several projects in one config are unnamed.
When a nested config matches only through a fallback matcher, the plan keeps
both its candidate command and the confirmed command from a broader config.
For `testMatch: ["**/login.spec.ts", getMatcher()]`, a matching login file
belongs to the nested config alone if its exclusions are fully known.
An unknown `testIgnore` keeps both commands even for a literal match.
A single star in a mixed matcher proves a match only within one path segment.
For example, `**/smoke/*.spec.ts` can confirm `smoke/save.spec.ts`, while
`smoke/helpers/save.spec.ts` still needs fallback selection.

A Playwright list such as `projects: [{ testDir: "browser" }, ...makeProjects("desktop")]`
can reveal some tests while hiding others. The graph keeps the browser tests.
If it cannot resolve the spread, the plan reports `test-config-fallback` even
when no tests match. The fallback reason is
`Playwright projects could not be resolved statically`. A statically known
empty spread contributes no tests and causes no warning. A later root spread
that sets `projects: []` replaces the earlier list with the default project.
A conditional spread with simple reads and only unrelated options leaves
selection intact, including `...(enabled && { workers: 1 })` and alternatives
that spread nothing such as `undefined`, `false` or `null`. Factories returning
a list or a spread config can hide tests through mutations or earlier return
branches. This includes a variable initializer such as
`const count = projects.push(desktop)` before `return projects`. Previously
the plan could show just the original projects without a warning. Now it
keeps those projects and reports incomplete discovery. A simple read such
as `const count = projects.length` leaves the selection complete. A copy
of a known array or plain data object can also be complete, including
`{ ...projects[0] }` when the element is a plain object. Spreading an
unknown source, an object with a getter, or a custom iterable can execute
code. Direct reads such as `defaults[0].retries` can also run a getter.
Reading a stored length or a data property beside a differently named
getter does not run that getter.

Within a project factory, the planner tracks local declarations with a
single name and an initializer. Destructuring can run getters, iterators,
computed keys or default expressions. Even a harmless pattern or an
uninitialized local falls outside that analysis and makes discovery
incomplete. For plain data, use `const retries = defaults.retries` in
place of `const { retries } = defaults` and initialize locals where
they are declared.

Vitest plans retain unresolved setup diagnostics when an untraceable lockfile
change also triggers full-suite fallback. In a generic plan, `--include-glob`
limits unresolved setup diagnostics to fallbacks that contribute a matching test.

A named project factory can be recovered through one unambiguous `export *`.
A value-looking re-export of a name declared only by an erased TypeScript type
or interface does not shadow that star export. An ambient `declare global`
variable does not create a module-local runtime binding, so it does not shadow
the star export either. A runtime, merged, or unresolved local name still
shadows it; when that runtime factory cannot be read statically, the plan
remains incomplete instead of using the star candidate.

Vitest project and workspace factories follow the same completeness rule as
Playwright factories. When a factory returning `test.projects`, a config or
`test` spread, a project object, or a `defineWorkspace(...)` list executes a
mutating statement, an early branch, or a non-static variable initializer (such
as `const count = projects.push(...)`, spreading an unknown iterable, or
spreading/reading an object with a getter) before `return`, the plan keeps any
recoverable projects, reports `test-config-fallback` with reason
`Vitest projects could not be resolved statically`, and exits non-zero under
`--unresolved-config error`. Static length reads, literal array spreads, and
plain data object copies remain complete. The same warning applies when an
outer binding is reassigned before a factory reads it, when a spread copies an
imported object that defines a getter, and when `test.projects` is a
conditional or other expression the parser cannot read. An explicit
`projects: []` is a known empty list. An explicit `test.projects` whose
entries cannot be resolved does not fall back to the root project's include
patterns; filename discovery runs and the plan stays incomplete. Replacing
`test` with an object the parser cannot read clears the earlier name, include,
exclude, and setup fields. An opaque spread inside a nested `test` object does
not erase an outer `extends`.

Set [`testPlan.unresolvedConfig`](../configuration/test-plan.md#unresolved-runner-config)
to `error` in CI for a non-zero exit and an empty stdout. Pass
`--unresolved-config warn` or `--unresolved-config error` to override the
config for a single command. The default is `warn`.

### Playwright root overrides

A literal project list can be incomplete even when every entry is readable.
A later computed property can replace `projects`. A conditional spread can
also change the root `testDir` inherited by a project. When a config spreads
`profiles.web`, a later opaque spread inside `profiles` can replace `web`
itself. A final explicit `web` property restores a known selection.

The saved configs in `test-cases/codebase-analysis/playwright-mixed-projects/fixture`
show both cases. In `computed-direct.config.ts`, the root ends with
`projects: [{ testDir: "browser" }], [key]: []`. In
`conditional-directory.config.ts`, the named project inherits `"browser"`
unless `...(process.env.CI ? { testDir: "desktop" } : {})` overrides it.

Previously a plan could report the browser selection as complete. Now the
default policy retains recoverable tests and reports `test-config-fallback`
with reason `Playwright projects could not be resolved statically`, even if
no test matches. With `--unresolved-config error`, the same uncertainty
exits 2 with empty stdout. A known unrelated key such as
`workers` does not change selection.

### Direct test selection

The configured `direct` group selects changed tests (`via: self`) and tests
one reverse import-family or same-directory `TestOf` edge away from a changed
file. Those 1-hop importers consume the environment budget before the
`dependencies` group, so a tight `limit.percent` / `limit.files` cannot drop a
unit test that directly imports the changed source in favor of a longer
markdown or resource path. Multi-hop imports and markdown/resource/route hops
stay in `dependencies`.

`--direct-test-owner` requires an explicit framework and performs a bounded
owner query instead of configured planning. It selects changed tests owned by
that framework plus only framework-owned tests connected by exactly one reverse
canonical graph edge, then attaches their execution targets. It ignores the
selected environment's groups, includes/excludes, limits, samples, and fallback
policy; `--entrypoint`, `--limit-percent`, `--limit-files`, and
`--global-config-fallback` conflict with it, as does `--unresolved-config`. Direct-owner selection
is intentionally bounded to changed files and one reverse canonical graph edge;
use `no-mistakes tests impact <FILE>` for explicit entrypoint
traversal. Detailed results contain one `direct-test-owner` group. Above the
output threshold, `fallback_triggered` is true and `fallback_reason` recommends
the full suite. A compacted full-suite result omits the group and targets and
leaves `selected_tests` empty. Use
`--full-suite-threshold off --report-size-limit off` to list individual owners. Both forms report canonical graph warnings for dynamic resource calls
and globs that cannot be parsed in changed files, because they can make reverse owner selection incomplete.

Configured `fullSuiteTriggers.projects` entries may use `{ paths, targets }` to
select only the named Vitest or Playwright runner projects. These selections
report `configured-trigger`, keep `fallback_triggered` false, and are filtered
by the selected environment before limits are applied. Legacy boolean and path
list entries still request the framework-wide fallback. Trigger paths support
ordered `!` exclusions and later re-inclusions.

When a discovered test file changes, a matching structured `{ paths, targets }`
or named target trigger does not expand by default. The plan still selects the
changed test and tests that depend on it through the ordinary graph. Set
`includeChangedTests: true` on the specific structured trigger that should
expand from changed tests. Legacy full-suite trigger forms are unchanged.

For revision and inline-diff inputs, changes to the root `.no-mistakes` config
and `.no-mistakes/` fragments are compared semantically per framework.
Formatting-only changes do not invalidate tests, while a change to Vitest
configuration does not invalidate Playwright and vice versa. Inputs that
provide only a changed filename, or whose historical configuration cannot be
reconstructed and parsed, conservatively retain the configured global fallback.

For TypeScript and JavaScript workspaces, omitting `--tsconfig` resolves each
import with the nearest valid visible config whose `files`, `include`, and
`exclude` cover its importing file, walking upward through ancestor configs.
Project-referenced configs can also own files their project covers. Every valid
git-visible `tsconfig.json` participates. A `jsconfig.json` participates when no
visible `tsconfig.json` shares its directory, project references add their
configs. When no config covers a file, the nearest valid ancestor config is
used. A folder with several configs has its own rule, and the plan warns with
`tsconfig-ambiguous-ownership` when it leaves a file without a config; see
[Folders with several configs](../../monorepo-resolution.md#folders-with-several-configs).
A shared project change can therefore select tests from every workspace that actually
imports it, even when their path aliases conflict. Supplying `--tsconfig <FILE>`
forces one config for the whole plan and is intended as a debugging or
compatibility override.


A native test target can contain helpers alongside runnable tests. JSON marks
a selected helper with `kind: "support"`. Use each selected file's
`targets[].runner_args` for the Swift XCTest regex or the VSTest
`FullyQualifiedName~` filter. The VSTest command-length budget applies to
each execution target independently: one oversized linked project keeps its
whole project command without widening another target's per-file filter.
A mapped file reports `full_suite: false`.
For `full_suite: true`, read `full_suite_reason` and retain the whole
target or project even when another file has a filter. The file still counts toward selection limits and
retains its reasons and execution targets, including when changed directly.
For Swift, keep ambiguous extension methods in the candidate set. An imported
base class can alias a scalar name such as `Int` to `Void`.
An explicit entrypoint keeps the native helper and follows its dependents,
just like a changed file. This includes Swift tests calling a free helper
function and C# tests using another part of a partial class. Bare Swift
helper calls resolve within the test target. Declared dependencies retain
their package edges. An unrelated sibling can reuse the same helper name.
Both plain and framework-specific plans trace a direct native match to
dependent files, such as the other half of a partial test class. Swift
discovery uses the manifest target root, including the repository root,
and honors literal `sources` and `exclude` lists.
Excluded files under a test target stay excluded even under `Tests/`.
When Swift computes a source list, discovery uses the target directory.
Explicit source matches take precedence, and equally specific matches retain
all candidate execution targets.
When a test target path is computed, conventional test paths in that package
remain eligible for fallback unless explicitly excluded.
Resolved targets take precedence over guessed directories. A YAML override changes
the file filters for the matching package and target. Dependencies use each target’s source membership even in shared directories. It keeps the SwiftPM
selector and leaves same-named targets in other packages alone.
Broad patterns apply only to that target’s members. When its root is computed,
an explicit include can identify unassigned files or correct a guessed owner
in the same package. Explicit exclusions also apply to unassigned files
outside the include list.
A package-wide include cannot move a file from a guessed sibling. A literal
include prefix naming the guessed directory or a path beneath it can correct
ownership. Direct selection and Swift package dependency tracing use the
same corrected targets. Equally specific includes retain all plausible targets
and their package dependencies. Codebase queries retain manifest ownership
with or without a relationship filter. The `--test swift` result filter still
uses configured test membership.

Swift recognizes direct `XCTestCase` subclasses, Swift Testing `@Test` functions
and `@Suite` types. An extension’s zero-argument `test…` instance method
stays eligible when its return type could be `Void`, including unknown aliases.
Static and class methods and methods declaring known value results such as
arrays or `String` do not establish XCTest eligibility. A matching type alias
in any candidate test target keeps the method eligible. A discarded expression
in a `Void` method does not change its signature. An explicit `@Test` still wins.
An incomplete Swift or C# parse keeps the file eligible.
The .NET check treats a method as a test when its attribute is one of these:

- A built-in xUnit, NUnit or MSTest attribute such as `[Fact]`, `[Test]`,
  `[TestMethod]` or `[STATestMethod]`, or `[Property]` from `FsCheck.Xunit` or
  `FsCheck.NUnit`.
- A class that extends one, directly or through other classes, or that lists
  `ITestBuilder` or `ISimpleTestBuilder`. It must be declared by the project
  itself or by a project it references, such as a shared test library, and so
  must each class between it and the built-in attribute. Each of those projects
  must be configured, in `tests.dotnet.projects` or `tests.dotnet.solutions`:
  no other project is read, even through a project reference. A generic use such as
  `[Cases<int>]` matches `CasesAttribute<T>`.
- In a test project only, a name that ends in `Fact`, `Theory`, `Test`,
  `TestCase` or `TestMethod` with that capitalization, such as
  `[SkippableFact]`. A test project is marked `test: true`, sets a test
  property, references an xUnit, NUnit, MSTest, TUnit, Reqnroll, SpecFlow or
  `Microsoft.NET.Test.Sdk` package, or holds a test found by the two rules above.

xUnit's `BeforeAfterTestAttribute` is a hook around a test, so neither it nor a
class that extends it counts.

For any other test attribute, extend a built-in one or give it such a name.
Otherwise its class is left out of `--filter`.

Reqnroll and SpecFlow scenarios have no class in a `.cs` file to list. When a
project folder holds a `.feature` file, a `.cs` file with `Given`, `When`,
`Then` or `StepDefinition` methods in a `[Binding]` class selects the whole
project, with `full_suite_reason` "Scenarios in .feature files have no class to
list". The `.feature` files of a test project are test files of it, so a direct
edit of one selects the whole project. A project with its own `include` has only
the test files that `include` matches.

When the folder holds a `.feature` file and no file of the project has a step
definition, for example because the steps live in a referenced library, a change
to any `.cs` file of the project, or of a project it references directly or
through others, selects the whole project. So does a package change in the
project file, `Directory.Packages.props` or `packages.lock.json` when the plan
has a [baseline](#dependency-baselines), even when the folder holds no `.cs`
file. An edit to an ordinary test class of such a project runs the whole project
too.

Without explicit includes, .NET discovery keeps every compile member of
the configured test project, including linked helpers. A direct edit to a
shared helper selects each compiling test project even when their directories
are nested. For a linked test selected solely by project dependency edges,
the plan combines the owners reached by each change. A direct edit or a
reason that cannot be attributed to a project keeps every discovered owner.
Adding a recognized test method never removes a sibling file from discovery.
Explicit includes and exclusions still control the configured scope.

A plan works before `dotnet restore`. Test packages set `IsTestProject` in their
build files, so MSBuild can report it empty. An explicit value is kept. An empty
one makes a test project in these cases:

- Before a restore, the project references `TUnit`, `MSTest`,
  `Microsoft.Testing.Platform` or a package below it,
  `Microsoft.NET.Test.Sdk`, or xUnit (`xunit` or `xunit.*`).
- After a restore, for a project with several target frameworks, it references
  `TUnit` or `MSTest`. No other package counts here.
- In both cases, `EnableMSTestRunner`, `EnableNUnitRunner`,
  `UseMicrosoftTestingPlatformRunner` or `TestingPlatformDotnetTestSupport` is
  `true`, and either the project file itself sets it, or the project references
  a package named in the first case, `NUnit`, `NUnit3TestAdapter` or
  `MSTest.TestFramework`. A property that only `Directory.Build.props` or
  another import sets does not make a test project without such a package.

Mark any other test project `test: true`, such as one whose only test package is
`NUnit`.

A project with several target frameworks takes its default files from the
project file, because MSBuild lists none until one framework is chosen.

When MSBuild is unavailable, static discovery collects top-level properties
before compile items, so a later property group wins. A property assigned
inside a `Target` does not replace that value. Includes and removals then
apply against visible files. An SDK import uses the switch value at that
position. A skipped import widens membership at its position among compile
items. XML escapes are decoded before splitting
file lists, so a directory such as `R&D` stays intact. Each `Exclude`
filters only its own `Include`.
Static analysis follows visible literal imports, including the nearest
`Directory.Build.props` and `Directory.Build.targets`. With a root `Sdk`
attribute, props load before the project body and targets load after it.
That order applies inside the property pass and again inside the item pass.
With explicit SDK imports, check the value of `ImportDirectoryBuildProps` or
`ImportDirectoryBuildTargets` at the corresponding import. A later settings
file can re-enable targets. If the setting is uncertain, static discovery
keeps possible additions without applying uncertain removals.
An unresolved import or compile expression can add files even when default
compile items are disabled. Static analysis keeps visible C# candidates under
that project, excluding build directories. A literal prefix that ends at a
directory boundary keeps candidates inside that directory only, so `linked/`
does not include `linked-old/`. A prefix that ends mid-component, such as
`../linked/Suite`, still matches the rest of that component. A known property
value is expanded before semicolon splitting, and an unknown property in the
same list stays unresolved, so later list entries stay candidates even when
they resolve outside the project directory. An unknown property can still
produce project-relative entries after a possible separator. A skipped import
drops property values and SDK import switches recorded before it, because the
unread file could have replaced them; a later unconditional literal still applies.
A wildcard before the expression keeps candidates beneath its last static
directory. The plan reports the unresolved include as
`dotnet-incomplete-project`. An import that is missing from the inventory,
unreadable, or past the visit cap reports that same warning with the import
path and reason. This can select extra files. When several
projects can own one file, a literal conditional member outranks a candidate
added only by widening an unresolved expression or malformed import.
An unconditional removal after an import still takes effect. A later
include can restore the file. A removal in a build target, a conditional
branch or a disabled import cannot prove that the file is absent. Successful
MSBuild evaluation remains authoritative, including an empty compile list.
A project with several target frameworks is the exception: MSBuild lists none
of its default files, so the files that the project file gives are added.
`EnableDefaultCompileItems=false` set only in an imported file such as
`Directory.Build.props` is not seen there. A file that MSBuild listed stays a
definite member. An added file under an unknown condition is a speculative
member or removal, as without the SDK, except that the project keeps its own
references to it.
Wildcards (`*`, `?` and `**`) ignore case on
Windows. Brackets in filenames remain literal.
Changes to a referenced project’s C# sources reach tests through direct and
transitive project references, including when there is no symbol reference.

For `unreadable-source` in `warnings`, fix the encoding or permissions of the
source or manifest in `file`, then plan again. A test connected through that
file can be missing from the selection. See
[source encodings](../../limits-and-fallbacks.md#source-encodings).

When `unreadable-source` names the removed side of a queue worker, regenerate
the patch with `git diff --text` and without `-D`, then pass the complete diff
to `--diff-stdin`. If the warning remains, run the affected enqueue tests
separately. The plan keeps jobs it could recover, widens the live worker when
a fragment holds no registration, and may still miss other removed jobs.

For `unreadable-markdown` in `warnings`, the Markdown page in `file` could not be
read, so its links are unknown and could lead to a changed file. Every test that
depends on the page is selected, with the page as `changed_file` in the reason. Fix
the page (restore it, make it readable, or save it as UTF-8) to narrow the
selection again. In a detailed plan, a change only that page could account for stays in
`unaccounted_changed_files`. `--format commands` and `--format paths` print the
warning on `stderr`. Without a framework, `--format commands` then exits 2,
because the selected tests have no run targets: name the framework, as in
`tests plan vitest`.

For `dotnet-msbuild-fallback` in `warnings`, fix the read, XML or first MSBuild
error shown for the project or imported MSBuild file in `file`, or restore the
configured project path. Without the SDK, a malformed imported MSBuild file such
as `Directory.Build.props` appears once under its own `file` with `(affects
...)`, one warning with `file` set to `.` lists the valid projects evaluated
statically, and missing, unreadable or invalid project files carry their own
`file` and reason. `--format commands` and `--format paths` print these warnings
on `stderr`. Install the SDK and put `dotnet` on PATH. Tests from readable
projects remain selected, and the warning does not trigger a full-suite run or
change the exit code.

For `empty-queue-glob` in `warnings`, correct the `projects.<name>.queues` glob at
`file` and `line`. It matches no file, so queue edges of Kafka topics and of
languages other than TypeScript and JavaScript, and the tests behind them, can be
missing. Queue edges between TypeScript and JavaScript files do not depend on the
globs here, so tests of a producer outside `enqueues` are selected too.
`--format commands` and `--format paths` print this warning on `stderr`. The exit
code is unchanged.

For `dotnet-incomplete-project`, repair the indicated project or imported
MSBuild XML, make a skipped import readable and inside the visit cap, or
evaluate the unresolved compile include, and rerun the plan.
Static discovery can recover complete earlier items, even inside an unclosed
item group. When malformed XML precedes the first completed item, the recovered
project root still allows inherited build files to add linked tests.
For conditional aliases, check the project's evaluated `DefineConstants`.
Build targets can add SDK symbols later, so a missing constant stays unknown.
Unknown conditions and speculative compile items cannot establish that
a competing test attribute is hidden.

For `[Fact]`, the planner looks up both `Fact` and `FactAttribute`. Each can
resolve through a local or project-wide alias or namespace import. With
the xUnit namespace imported, even `using Fact = System.String;` leaves the method eligible
through the xUnit `FactAttribute`. A verbatim final identifier such as `[@Check]`
uses only its exact spelling. Escapes on qualifiers such as `[@Suite.Fact]`
leave both spellings available. A linked file stays eligible if any compiling
project recognizes a test method.
These are syntax checks. A helper named `MockTests.swift` can be marked even if it
mentions `@Test` in a string. For Swift, indirect base classes and custom
attributes may need separate handling. Missing or incomplete parses leave the field
absent, so absence alone does not guarantee a runnable class.

Java and Kotlin inspect the runner in
`@RunWith`, including explicit imports and Kotlin aliases. `Suite`, `Enclosed`
and `Categories` keep the abstract base as a suite entry point. Ordinary
runners such as SpringRunner, RobolectricTestRunner, Parameterized and
MockitoJUnitRunner select only concrete subclasses. Mockito's nested
`StrictStubs`, `Silent` and `Strict` follow the same rule. An unrelated
`Other.StrictStubs` stays unknown. Unknown runners and `JUnitPlatform`,
which can also launch suites, keep both the base and concrete subclasses.

Dotnet and Swift plans require explicit config to build the native source graph
that maps changed source files to test projects or targets. `tests.dotnet.projects`
or `tests.dotnet.solutions`, and `tests.swift.packages`, are the source-graph
inputs. If native tests are discoverable but the native source/project change
cannot be traced, the plan falls back to the framework-scoped discovered tests
and sets `fallback_triggered` with a `fallback_reason`.

Example native workspace config:

```yaml
tests:
  dotnet:
    solutions:
      - dotnet-clients/App.sln
    projects:
      app:
        project: dotnet-clients/src/App/App.csproj
      app-tests:
        project: dotnet-clients/tests/App.Tests/App.Tests.csproj
        test: true
  swift:
    packages:
      - swift-clients/core
      - swift-clients/ui
    baseCommands:
      swift-clients/ui:
        - /opt/swift-6.3/usr/bin/swift
        - test
```

`tests.swift.baseCommands` is an optional argv map keyed by a declared package.
Unset packages still render `swift test`. The array is not a shell command:
`tests plan` and `tests targets` append `--package-path` and `--filter` as
later argv elements and do not execute the runner.

Keep these paths scoped to the native workspaces you want analyzed; no
repository-wide `.csproj`, `.sln`, `.slnx`, `Package.swift`, or
`Package@swift-*.swift` scan runs by default.

`--format commands` prints the exact runner commands for selected execution
targets, sorted by that rendered string. A `baseCommands` override can therefore
print before `swift test`. JSON order is unchanged. Use it when an agent needs
runnable commands instead of test paths or a structured plan.

Node API: `testsPlan(options)`.

Plans also trace supported literal filesystem resources through `resource`
edges. JSON reasons expose call-site provenance in optional `via_details`,
aligned with `via`; non-JSON formats remain test-only. Dynamic paths, glob
patterns, and cwd values are reported as warnings rather than treated as a
global fallback. Resource impact is extension-agnostic: a Vitest test that
statically consumes a Markdown file or GitHub Actions workflow is selected when
that resource changes.

Framework selection filters test endpoints before graph traversal terminates.
`tests plan vitest` can terminate only at Vitest-owned tests, and
`tests plan playwright` only at Playwright-owned tests; canonical dependency and
resource edges between ordinary files remain available to both traversals.
For conditional workspace exports and package-private `#` imports, check the
owning project's conditions: Vitest reads `resolve.conditions`,
`ssr.resolve.conditions` and the test environment, while Jest reads
`testEnvironmentOptions.customExportConditions` and the test environment's
defaults. Literal lists narrow custom conditions. A computed list can retain
multiple targets, and a Vitest plan keeps both development and production when
either mode can run. A shared test qualifies through any of its projects.
Jest also reads `testEnvironment` and `testEnvironmentOptions` from a `preset`
(the project's own keys win over the preset's), and each test file can replace
its environment with a `@jest-environment` docblock and merge options over the
project's with `@jest-environment-options`; a project's explicit condition
list still applies under a docblock environment. Docblocks are read as Jest
reads them: only the file's first block comment, with nothing but whitespace
before it (not a shebang or a license comment), a pragma starting its comment
line, a continued value joined over the following lines, and a repeated pragma
invalid. An unknown docblock environment, a repeated pragma, docblock options
that are not valid JSON, or an unreadable preset the project does not
override keeps every conditional target and warns. Runner
condition edges add to the base graph rather than replacing it: a change to
one branch can also select a test that resolves a different branch, so a few
extra tests can appear, but an affected test is never dropped. Use
`tests plan` or `impacted-checks` to see this impact. `resolve-check` and
`dependents` keep ordinary resolution. The same file inventory and
build-output exclusions still apply.

`tests plan jest` uses explicit `tests.jest.configs` (or `tests.jest.projects`),
supporting JS/TS configs, JSON configs, and `package.json` `"jest"` blocks. It
resolves `projects` (inline objects, config/directory paths, and globs),
`rootDir`, `roots`, `testMatch`, `testRegex`, `testPathIgnorePatterns` (as
full-path regexes), `testEnvironment`,
`testEnvironmentOptions.customExportConditions`, `setupFiles`,
`setupFilesAfterEnv`, `globalSetup`, `globalTeardown`, `moduleNameMapper`, and
`testTimeout`, scoping setup edges and module aliases to each project and
emitting `--selectProjects` for named
projects. Jest regexes support lookaround. If a pattern cannot compile, the
planner skips that pattern and reports `jest-invalid-pattern` with its option
and config file. Check these warnings for incomplete selection. Setup edges
and warnings retain the declaring Jest option.
Named projects use `--runTestsByPath` after `--selectProjects` to separate
file arguments from project names. A simple factory may return a literal
configuration object. Local matcher array spreads are expanded. Unresolved
projects, factories and matcher spreads produce `test-config-fallback` warnings
and honor `--unresolved-config error`. Setup fallback uses the project root
even when `roots` restricts test discovery to a subdirectory.
Empty `configs: []` disables Jest discovery; there is no default-on
`jest.config.*` scan. Jest plans do not copy Vitest `setupFiles` / `globalSetup`
edges.
For an unread Vitest `include` entry, check the owning project's exclusions
and whether the file imports Vitest or calls a global test API. Give tests
using custom wrappers an explicit glob. For Jest, inspect
`possible-jest-mapper` reasons for tests reached through a runtime mapper.
Use literal targets, `path.join` or `path.resolve` with literal segments and
`__dirname` or `import.meta.dirname`, or a template rooted at `__dirname`.
A root config can also use `process.cwd()`. Package `require.resolve` targets
can lead to a workspace dependency. For `pathsToModuleNameMapper`, import
the tsconfig and pass its `compilerOptions.paths` and a literal `prefix`.
This works both directly and in a mapper spread. When keys remain unknown,
declared packages and Node built-ins do not count as unresolved imports.
Changes to README.md and package.json do not trigger mapper fallback.

If an unread setup list selects tests after a documentation or asset edit,
check whether a callback adds or changes `setupFiles` or `globalSetup`.
Vitest keeps any change in the owning scope. Jest also does so when
`moduleFileExtensions` contains a spread or cannot be read. Use a literal
extension list to restrict Jest to module changes. Logging a setup list or
loading dotenv alongside `require.resolve("./setup.js")` does not make the
list unreadable. Both runners also read `path.join(__dirname, "setup.js")`.
Vitest retains its existing fallback for `path.resolve` setup entries.

Vitest `setupFiles` and `globalSetup` are included in the test dependency
graph automatically. Cloudflare Workers pool configs (`poolOptions.workers` in
`defineWorkersConfig` / `defineWorkersProject`, and `cloudflareTest(...)` from
`@cloudflare/vitest-pool-workers` or `@cloudflare/vitest-plugin`, including
namespace imports such as `cf.cloudflareTest(...)`) also link
their static `wrangler.configPath` (`.json`, `.jsonc`, `.toml`), Worker `main`
(including `env.<environment>.main` overrides when `wrangler.environment` is
set), and transitive runtime imports of `main` to the project's tests. Literal
computed property keys such as `["configPath"]` match the corresponding plain
key. Readable object spreads in `poolOptions`, `workers`, `wrangler`, `plugins`,
and `cloudflareTest(...)` options (plus `const`-bound `cloudflareTest(...)`
plugins) are followed, with later spreads overriding earlier keys; unreadable,
reassigned, or member-mutated bindings and spreads fall back conservatively.
Replacing a `test` object drops `poolOptions.workers` inputs from the replaced
`test` while keeping outer `plugins` inputs. A computed `wrangler.environment`
(such as `process.env.CF_ENV` or a reassigned variable) follows both the
top-level `main` and every `env.<name>.main` in that Wrangler file and marks
the input as dynamic so the plan warns. A Wrangler file without an explicit
`main` that cannot be read or parsed, or a dynamic `workers`, `wrangler`,
`configPath`, `config`, or `main` expression, falls back conservatively with
field `poolOptions.workers` or `cloudflareTest` instead of omitting tests. Literal setup paths resolve from each effective Vitest project
root, with or without a leading `./`; package and tsconfig alias resolution takes
precedence over a project-relative fallback. A change to either configured module, or to a static
import/re-export reachable from one, selects only the tests owned by that
Vitest project. Explicit `tests.vitest.projects.<name>.setup_files` declarations
also add setup dependencies from repository-relative paths, scoped to the
policy's include/exclude patterns. Vitest 5 inline projects inherit setup files
and aliases by default. Set `extends: false` to opt out or use `[]` to clear
a setup list. With a local dependency range limited to Vitest 4 or earlier,
set `extends: true` to inherit. A referenced config can register its own
projects starting in Vitest 5. The plan uses the qualified project name,
for example `pkg (unit)`. A static string `extends` value on an
inline project (for example `extends: './vite.config.js'`) inherits that
config's `setupFiles` and `globalSetup`; local values are appended. A config
referenced as a string in `test.projects` is parsed as an independent config
and does not inherit the referencing config's setup fields.
Literal CommonJS project arrays are also supported as direct `require(...)`
entries or spreads. Named `projects` bindings destructured from a literal
require resolve static `module.exports.projects` and
`module.exports = { projects: [...] }` assignments; computed, dynamic, and
cyclic forms remain unsupported.
Direct requires only follow an exact `module.exports = [...]` assignment:
`module.exports.default` and `exports.default` remain object members, not
project arrays. Negated strings in supported imported arrays suppress matching
outer project strings before either config is parsed.
For supported inline objects, a nested `test` object owns `setupFiles` and
`globalSetup`; same-named outer fields are ignored regardless of direct or
static-spread declaration order.

For a repository plan without root or explicit Vitest projects, workspace
members use their own `vitest.config.*` or, if absent, `vite.config.*`.
The plan also loads each member’s `vitest.workspace.*` and `vitest.projects.*`
files alongside that config.
Run inferred targets from their `cwd` using the emitted relative arguments.
A `vitest-filename-fallback` warning means a selected file may need another
config. List all such configs in `tests.vitest.configs` and map them with
`tests.vitest.workingDirectories`. For a `test-config-fallback` warning about
`test.typecheck`, use a literal `enabled` flag and static `include` and
`exclude` arrays, or run the full package with type checking. With
`--unresolved-config error`, dynamic typecheck settings can fail the plan
for an inferred or explicitly listed package even on an unrelated change.

Vitest workspace configs may export a project array directly or through
`defineWorkspace([...])`. With no `tests.vitest.configs`, root
`vitest.workspace.*` and `vitest.projects.*` files are discovered by default,
including JSON. JSON arrays accept static inline project objects and string
project paths/globs. Inline project `name` values may be a string or Vitest's
`{ "label", "color" }` object; its `label` is used for `--project`.
A project glob matches both visible files and visible
project folders. Folder matches select one conventional config directly inside
each matched project root, preferring `vitest.config.*` over `vite.config.*`;
nested roots require their own folder glob. Explicit project config-file globs
can select multiple files and recognize suffixes such as
`vitest.config.unit.ts` and
`vite.config.e2e.js`.
When a root workspace/project-array source is present, it is the default
discovery source instead of sibling `vitest.config.*`; list that config from
the workspace explicitly when it is also a project.
An exact folder project string remains a folder project rather than resolving
an `index` module. CommonJS workspace files may also use a direct literal
`module.exports = require('./projects.cjs')`; chained or dynamic requires stay
unsupported.
`defineWorkspace` is static through a named ESM import, an ESM namespace, or a
direct `require('vitest/config')` namespace; ESM defaults and CommonJS
`.default` members remain unsupported dynamic forms.

Setup values are extracted statically from string and array forms. Dynamic
expressions, unresolved literal modules, and unavailable static inline config
`extends` targets produce a JSON warning with the declaring config, field, and
project. When such a declaration is relevant, the plan conservatively selects
the affected owner scope (or the discovered Vitest framework set when ownership
cannot be determined) and sets `fallback_triggered` and `fallback_reason`. This
safety fallback does not require `--global-config-fallback`. It is the
unprovable-selection exception:
widening stays inside that Vitest owner, or the discovered Vitest set when the
owner is unknown, and never selects another framework. Its bounded helper
closure follows ordinary static imports/re-exports and literal CommonJS
`require(...)` or
`require.resolve(...)` dependencies, retaining their edits and deletions as
owner triggers. Static CommonJS setup bindings may use direct members or
destructured aliases, and helpers may expose named values through
`module.exports = { ... }`; computed or non-literal forms are not followed.

Resolved paths use `via: ["vitest-setup"]`. JSON may also contain the optional
aligned `via_details` array; its `{ "type": "vitest-setup", "field":
"setupFiles" | "globalSetup" }` entry names the setup field responsible for
that edge. `tests why` and `tests graph` expose the same structured `detail`.

`dotnet` plans require configured `.csproj`, `.sln`, or `.slnx` paths. They select
changed C# test files directly and select dependent C# tests through namespace
imports, type references, and `.csproj` `ProjectReference` edges. When native
tests are discoverable but the source/project change cannot be traced, the plan
falls back to the framework-scoped discovered tests and reports
`fallback_triggered`/`fallback_reason`. That widening is the
unprovable-selection exception
and stays inside the discovered Dotnet tests. It does not require
`--global-config-fallback`. Command output uses `dotnet test
<project.csproj> --no-restore` and appends `--filter` when all selected
files have known classes. Grouped commands combine the classes once per
runner target. When at least one Dotnet test project is
configured under `tests.dotnet`, configured project ownership is authoritative:
include every test project you want discovered, because unowned `.cs` files in
test directories—including `[Fact]` suites in unlisted projects or
non-`[Fact]`/`[Theory]` helper files—are skipped by filename fallback rather than
emitting a bare `dotnet test --no-restore` command. If no project target owns a
fallback-selected test, the fallback command is `dotnet test --no-restore`.

`swift` plans require `tests.swift.packages` config. They select changed Swift
tests directly and select dependent Swift tests through Swift graph edges and
HTTP route edges. When native tests are discoverable but the source/project
change cannot be traced, the plan falls back to the framework-scoped discovered
tests and reports `fallback_triggered`/`fallback_reason`. That widening is the
same unprovable-selection exception
and stays inside the discovered Swift tests. It does not require
`--global-config-fallback`. When Swift packages, Xcode containers, or Swift
projects are configured, configured ownership is authoritative: unconfigured
`.swift` files outside those roots (such as unconfigured XcodeGen app tests) are
skipped by filename fallback rather than emitting a root
`swift test --filter ...` command. Each such file that changed directly (also
kept in `unaccounted_changed_files`) or was omitted during a fallback emits an
`unconfigured-swift-test` warning naming `tests.swift.packages`,
`tests.swift.xcode`, and `tests.swift.projects`. A candidate test file inside a
complete SwiftPM package folder that belongs to no target and is not excluded by
that manifest (for example an unconfigured app beneath a root package) is also
skipped and emits `unconfigured-swift-test` stating it belongs to no test
target; non-test target sources and manifest exclusions emit no warning, and
nested packages are judged by the innermost package folder. A `.swift` file
under a test target's root that its explicit `sources` list leaves out also
emits `unconfigured-swift-test`, unless the manifest or `tests.swift.projects`
excludes it. Packages with a target whose `path` had to be guessed because it is
computed emit no `unconfigured-swift-test` warning, while test selection stays
unchanged and adjacent unconfigured apps or nested packages with known roots
still warn. Incomplete configured roots keep filename fallback scoped inside
their own folder: SwiftPM
packages with missing or unparseable manifests, unresolved test target roots, or
manifest gaps (excluding complete nested SwiftPM packages), and Xcode projects
or workspaces with missing or malformed manifests or unreadable test-target
members or groups. When Swift facts are unavailable, filename fallback remains
active.

Cargo execution targets come from visible manifests, including the actual
package name, `--manifest-path`, and `--lib`/`--bin`/`--test` selector. A filename
inside `src/**/tests/` never becomes a fabricated integration-test name.
Ambiguous helpers, missing package ownership, disabled targets, and unsupported
feature-gated targets have empty `targets` and a `cargo-target-unresolved`
warning. Inspect warnings before treating an empty execution list as complete.
Package-wide source fallback remains opt-in through `tests.rust.packages` and
is reported by `fallback_triggered`/`fallback_reason`.

Visible exact Cargo target entries outside their declaring package directory
retain that declaring package and selector. When several selected packages
declare the same entry, all enabled targets are returned deterministically.
Configured package scopes still apply to the declaring packages; external
entries do not make neighboring helpers or other packages eligible.

### Vitest aliases

For `resolve.alias` and `test.alias`, use a plain object or an array of
`{ find, replacement }` entries. Local constants, imported maps and arrays,
and their spreads work. String keys match whole segments, including prefixes
like `@lib/`. Arrays also accept supported regex literals without flags.
The planner follows those regexes, but runtime checks treat them as unknown.
For a static map, the identity conversion
`Object.entries(map).map(([find, replacement]) => ({ find, replacement }))`
also works.

Use string replacements, config-relative `path.resolve(__dirname, ...)`,
or `fileURLToPath(new URL(..., import.meta.url))` with a literal path.
Avoid percent-encoded paths. Use `process.cwd()` in `resolve` only when
the command runs from the repository root. Rewrite flagged regexes,
`customResolver`, environment reads, arbitrary calls, transformed mappings
and mutated maps as explicit static entries.

Each affected config or imported file gets one `test-config-fallback`
warning per field with the first unreadable line, count and rewrite advice.
`--unresolved-config error` exits 2. Otherwise an unreached non-test change
to a JavaScript or TypeScript module, JSON, stylesheet, Vue or Svelte
component, or Vite-built-in image, media, font, text, PDF, web manifest, or
WebAssembly asset selects the owning project's tests, or all discovered
Vitest tests if the owner is unknown, within the remaining global
limit. Other formats, such as Markdown or YAML, do not widen the plan through
this fallback, even when imported with `?raw`, `?url` or a plugin. Changes already traced through readable entries keep their narrow
selection.

### Vitest barrel tracing

Vitest dependency selection traces named imports through pure re-export
barrels, including star and renamed re-exports. A change in a re-exported
module selects tests whose dependency paths reach one of its exports. Reason
paths show barrel symbols as `file#export`. Namespace imports, dynamic
imports, and literal `vi.importActual` or `vi.importMock` calls keep
file-level selection. The planner also keeps file-level paths for project
module initialization through runtime re-exports and for edits to the barrel
itself.

Static imports, top-level `await import()` and top-level `require()` can
run initializers as soon as a barrel loads. This applies to local files
and workspace packages. A TypeScript alias can point to a shim while
Vitest loads the workspace entry. The planner retains both paths.
This includes imported assets such as JSON and filesystem reads
that feed module initialization. Immediately invoked functions can also
load dependencies during evaluation, including through `.call` and `.apply`.
A lazy loader selects callers of that loader. A field import runs on
construction, so a module that constructs the class while loading can
also initialize the package. An exported factory can construct a private
class later. Tests of that factory keep dependencies loaded by fields
and auto-accessors, including dynamic imports of JSON assets. A filesystem
read in an instance auto-accessor also waits for construction. Static
accessors, computed keys and decorators run when the class is defined.

A valid JSON import used only inside an exported function does not select
tests that import only a sibling export when the planner can establish
Vitest's built-in JSON handling. For example, a theme change reaches tests
of `getTheme()` but skips tests of an unrelated label. Registering that
theme at module scope still selects both. The planner keeps the broader
selection for custom plugins or configurations whose transforms it cannot
determine.
A callback passed to an executing call can run during initialization,
including in an awaited promise chain. Returning a loader leaves its
import deferred. Type-only consumers stay eligible for edits to the
types they import. Initialization cannot cross a type-only edge.
Closed literals such as `{ warm: ['amber'] }` select consumers of the
export. Computed keys, spreads, and calls can run code while the module
loads, so the planner keeps the broader runtime paths for them.

A path-only request describes the current checkout. When a patch removes
code, the planner checks the previous module body and compares its static
runtime imports and re-exports in load order. A value export that becomes
type-only can erase a load even when the import text stays the same.
The planner compares the order of surviving TypeScript imports and
runtime re-exports together. Switching between two imports of the same
module can move its initialization across an intervening re-export.
The planner checks load order with empty re-exports both retained and
erased because TypeScript transforms differ on this point. Changing
a method on the same imported value keeps the edit narrow. JavaScript
imports remain present regardless of how the function uses them.
A removed initializer, changed load order, or incomplete patch keeps
tests that load the barrel.

### Next.js routing changes in Playwright plans

For a config-only change, run `no-mistakes tests plan playwright --root . --changed-file next.config.ts`.
Look for `via: ["route"]` on specs that follow redirects or rewrites, including
captured parameters. Direct visits also depend on the config when they need
the app’s `basePath`. For example, with `basePath: '/market'`, a visit to
`/market/fruit/42` depends on the mount even without a rewrite.

### Backend changes in Playwright plans

A [configured HTTP client call](../configuration/tests.md#http-client-helpers)
can connect a spec's page to a server route handler. Changes to the handler
or an imported service then select the spec through the coverage group.
Barrel modules re-exporting API clients are traced by the export each page or
spec imports rather than fanning out to every consumer of the barrel.
An ordinary client module whose helper call sits in an exported function is
narrowed the same way: the plan selects only importers of that export and keeps
every importer it cannot narrow (namespace, dynamic, or side-effect imports).
The function may be the initializer, or the first argument of a call that
defers it: React's `cache`, `unstable_cache` from `next/cache`, or a function
in the same file that returns its argument or returns a function which calls
it, as in `cache(async () => client.get("/user"))`. Any other call stays on
the whole module, including `IDS.map`, `.then`, `setInterval`,
`store.subscribe`, a wrapper that calls its argument, a name argument, and a
nested call. A named
re-export through a module that does not bind that name, and does not run code
while it loads, carries only that name. A page that imports another export of
the module drops out. When that source is itself a barrel, the plan keeps the
whole file. Binding the name, a load-time side effect, or `export *`
keeps the whole module. A spec that reaches that re-export is still a path to
the change, including when the page imports the mixed module through a folder
barrel, so the plan does not warn `playwright-backend-unreachable` while
selecting it. A repository with no pure barrel still keeps every importer of
a changed client file. An unread `goto` that can open the page still warns
`playwright-navigation-unresolved`. A type-only `import("./client").Name` names that type
and is not a runtime dependency of another export. A runtime `import()` of the
same module still selects its page. A type reference with no proved name stays
on the whole module.
Named imports stay precise when the importing client also calls a backend route.
For a named function expression assigned to an exported variable, the reason
path uses the exported variable name in `file#export`.

`playwright-backend-unreachable` means a changed runtime server source file
(an analyzable JS/TS module still present on disk) in scope of a configured
`type: server` project has no path to a discovered spec. When that project
declares `routes`, a changed server file outside the routes' static import
closure is absent from the Playwright graph and does not warn; a changed file
inside the closure warns when no discovered spec reaches it. If a file in that
closure cannot be read, the closure is incomplete and the project keeps the
prior project-scope warning eligibility. Projects without `routes` keep the
project-scope graph and warning behavior. Files excluded by the server
project's `exclude` globs or outside its `include` globs (see
[Projects](../configuration/projects.md)) are skipped, along with deleted files,
non-code files (such as `.md`, `.sql`, `.json`, or `.yml`), `.d.ts`
declarations, test files, test-helper/mock/fixture directories (`test-helpers`,
`test-utils`, `__tests__`, `__mocks__`, `__fixtures__`), and runner setup or
config files. A server project with no `root` uses the plan's `--root`
directory. A plan can still return sampled specs alongside this warning.

`playwright-browser-setting-unreadable` means that a project's `baseURL` or
`testIdAttribute` cannot be read statically, for example
`baseURL: process.env.BASE_URL`, and that this cost a match: a spec opens an
absolute URL of the app that matches nothing although its path is a known route, or
a `getByTestId` call matches no selector in any app. The URL can be in the spec or
in a page object, fixture or helper that it uses; the message gives the file and
line. The plan can miss the specs that the message names: apply the fix, or run
them too. There is one warning for each config line. See
[`playwright check`](playwright-check.md) for the fixes and for the origins that
count as the app.

`playwright-http-helper-skipped` identifies a configured helper call whose URL
could not be linked statically. It includes the call's file, line, and reason
even when another spec reaches the changed backend through a static call.

`playwright-navigation-unresolved` can point to a suite `.use()` call when the
planner cannot tell whether imported settings change the page or base URL
for a relative visit. Every discovered spec with this uncertainty gets a
warning, even when selected and regardless of the changed files. Use a
statically bound Playwright test object and literal options.

The same warning can identify a `goto` call that a discovered spec
reaches, directly or through a page object, fixture or helper, with a URL that
static code does not define, or defines only in part. The plan reports this URL warning only when
a page the call can open uses a changed file and the plan does not select the spec.
The message names up to three specs. Fix the call, or run the named specs too:

- Pass a root-relative path (`/settings`) as a string literal, a `const`, a member
  of a route object, or the result of a function that returns one. Do not start a
  template with an unknown part (`${base}/users`).
- An unknown segment (`/settings/${tab}`) links the spec to a dynamic page such as
  `/settings/[tab]`. A static page such as `/settings/billing` gives the warning
  instead, because `tab` can be `billing`. Pass each static path as a literal.
- Write a relative path such as `./settings` as a root-relative one.
- Keep route constants in the repository. The graph does not read `node_modules`.
- Set a constant where it is declared. A URL that `Object.assign` or `declare const`
  provides has no value in static code.

The same warning without a `line` names a page object, fixture or helper that does
not parse. Fix its syntax error.

`playwright-app-binding-ambiguous` means the repository has multiple Next.js apps
and a discovered Playwright project needs an
[app binding](../configuration/tests.md#multiple-frontend-apps).
These warnings leave the plan's exit status unchanged.

## Semantic change reports

Use `--changes <file.json>` to consume a schemaVersion 1 report from
[`changes diff`](changes-diff.md). Category names, test-source globs, literal ID
match templates, fallback triggers and exclusions are declared in
[changes configuration](../configuration/changes.md).

```sh
no-mistakes tests plan vitest --root after --changes changes.json --format json
```

Relative `--changes` paths resolve against `--root` (matching `--config`); pass
a parent-relative path such as `../changes.json` or an absolute path if the
report sits outside `--root`.

Changed, added and removed IDs select matching test files in union with the
ordinary plan: `changedFiles` recorded in the report (files matched by no
category's `paths`) are planned through the import graph just like
`--changed-file`, and combine with any explicit `--changed-file` or `--base`
inputs without triggering a full-suite fallback. If a `changedFiles` entry
cannot be traced without a baseline (such as a lockfile, manifest, global
config, or deleted file without `--base`), the planner falls back to the full
suite. Missing files, invalid JSON or schema, `complete: false`, unknown
categories, and any `unclassified` path (a file matched by a category's `paths`
that every matching category excluded or no rule could classify) select the full
suite with a structured `fallback_reason` and warning. This safety fallback does
not require opting into `--global-config-fallback`.

When a category sets `assertPureJsonLoader: true` (asserting that its loader
returns the parsed JSON unchanged and neither branches on nor exposes anything
else from the fixture) and uses the complete literal loader call as its `match`
template (such as `loadFixture("{id}")`), and the report carries
`attributePaths` for a fixture ID, the planner can select only the JavaScript
and TypeScript test files that read a changed path. By default
(`assertPureJsonLoader` unset or `false`), categories ignore `attributePaths`
and select every test matching the fixture. It follows static property access,
object destructuring, and immutable local aliases. A test that reads an entire
changed object also matches changes inside that object. Passing the fixture
itself to another function, spreading it, iterating over it, calling the loader
with a non-literal argument, or referencing the loader or its module export
outside a direct literal call (namespace import, renamed import, local
re-binding, aliasing, passing as a value, re-exporting, dynamic `import()`, or
`require()`) keeps the test selected. If the report has no paths for an ID or
the planner cannot trace a matching file's reads, it keeps the whole-fixture
selection for that ID or file. Duplicate keys in `attributePaths` invalidate
the report and trigger full-suite fallback.

A path trigger marked `supersededByChanges` is suppressed only for a trusted
report. Without the flag, existing path-trigger behavior is unchanged. Unmatched
IDs use the category's named trigger, or full-suite fallback. Matching reuses the
session's prepared sources. Node uses `testsPlan({ root, changes: "changes.json" })`;
the direct-test-owner mode cannot be combined with `changes`.

### JSON asset changes

Configured JSON assets can use a unified diff to select tests for individual
keys. A join can match an ID inside a wrapped object, including a property
name containing dots. Ambiguous object IDs keep whole-file selection.
A namespace that escapes static analysis keeps whole-file selection if it
can expose a catalog reader. An explicit export can hide a reader from a
plain star export, allowing unrelated tests to drop out of the plan.
Passing `String` to a parameter named `require` does not rule out a catalog
load. A replaced global can load the reader through either a quoted path
or a template literal without substitutions. Test plans follow the loader
even when the test has no other import of that module. A nearer local
binding shadows the parameter. When an exported helper receives a loader,
an inline callback can load a module beside the calling test even if the
helper has a different module with that same name beside it.
A named or namespace callback imported through a re-export keeps its
original module as the base. For a CommonJS callback assigned to
`module.exports`, the planner follows static CommonJS forwarding assignments
to the file defining the callback. Later top-level assignments replace earlier
forwards. Reassigning the same object preserves its members, including
when the `exports` alias reconnects to `module.exports`. A Node default import uses the whole CommonJS value even when
that value has a separate `default` property. Chained assignments keep the
original receiver and nested reads retain the enclosing group. Project-scoped plans follow those paths
outside the project root when the files are visible to the repository.
With `--symbols`, an exported accessor can still narrow the plan when its
local binding reads the changed catalog and all reads are accounted for.
A type query adds no runtime use. An exported arrow function can provide
the same evidence as a function declaration.
A reader nested in a TypeScript namespace keeps whole-file selection
with or without symbol traversal.
In a selected test's reason, the `asset` hop includes a
`json-asset-key` detail listing the changed keys and leads to the file that
uses them. When the planner cannot narrow an asset safely, the
`json-asset-key-fallback` warning states why the planner traced the whole
file. Key selection can only narrow the ordinary plan. The changed-file
inventory continues to list the original JSON path. With `keyJoin`, reason
keys are the final accessor arguments. Wrapped arrays join on both the changed
array path and the record IDs, as well as full record paths and enclosing object
keys. A change to a join file follows the remaining steps from both sides of the
edit.

This works with the configured Vitest, Playwright, and Jest plans and the
combined plan. See [JSON asset configuration](../configuration/test-plan.md#json-assets).

## Cargo and Rust workspace plans

```sh
no-mistakes tests plan cargo --root . --changed-file crates/core/src/alpha.rs --format json
no-mistakes tests plan cargo --root . --changed-file crates/app/fixtures/sample/input.txt --format commands
```

Run every `execution_targets` command. `selected_tests` has one entry per
file. When ordinary tests and doctests select the same library root, that entry
carries both targets and both reasons; `execution_targets` still uses a
separate `cargo test` command for `--doc`, including in Nextest plans. Use
`--full-suite-threshold=off` to inspect individual commands in a large plan.
Doctest selections are added after file limits and grouping. `--limit-files`
does not bound the number of affected libraries whose documentation is
selected, and a doctest addition is not reported separately in `groups` or
truncation.

The planner counts Rust code blocks including `rust`, `no_run`,
`should_panic`, `compile_fail`, `test_harness` and target-specific
`ignore-<target>` tags. It skips plain `ignore`, `text`, other languages and
libraries with `doctest = false`. For a `cargo-doctest-path` warning, replace
a computed path with a literal `#[doc = include_str!("../README.md")]` or run
`cargo test --doc -p <package>` for the affected library.

Configure Rust workspace packages and the runner in `.no-mistakes.yml`:

```yaml
tests:
  rust:
    runner: nextest # opt in to cargo nextest run. Omit for cargo test (cargo-test).
    packages:
      - crates/core
      - crates/app
```

- **Module-level selection:** `tests plan cargo` walks `Cargo.toml` target entrypoints, `mod`/`#[path]` declarations, `use`/`crate::` imports, `include!()` fragments, and static `fixtures/` or `test-cases/` references (`include_str!`, `include_bytes!`, `CARGO_MANIFEST_DIR`, saved-fixture helpers).
- Cargo follows expression arguments in bare `format!` and in standard `write!`, `writeln!`, `print!`, `println!`, `eprint!`, `eprintln!`, `panic!`, `todo!`, `unimplemented!`, `unreachable!` and `format_args!` calls, including their `std::` and `core::` paths. Empty argument lists add no reads. If a call still widens the plan, check for shadowing, an opaque nested macro, an incomplete argument list or a possible user-defined writer or formatting method in the package or its workspace dependencies.
- **Filterset merging:** Selected test modules under the same Cargo target are merged into one command per target with `-E 'test(/^(?:mod_a|mod_b)::/)'` for `nextest` (or `-- mod_a:: mod_b::` for `cargo-test`). Harness container roots (such as `tests/suite.rs` that declare `#[path]` submodules with no direct tests) stay excluded from sibling reverse-edge selection unless edited directly or included by a fallback.
- **Fail-closed fallbacks (`fallback_triggered: true`):** Changes or parse failures in root `Cargo.toml` or `Cargo.lock` expand to all configured packages unfiltered; member `Cargo.toml`, `build.rs`/`package.build` (including its statically resolved modules, `include!` fragments, and resource inputs, even when another package owns the file, which adds the reading package and its dependents on top of ordinary tracing, as well as incomplete or unreadable build script trees), `#[macro_export]`, or `proc-macro = true` crates expand to the owning crate plus its transitive workspace dependents unfiltered, while nested `build.rs` files used only by ordinary targets trace normally; local `macro_rules!`, dynamic `include!`, unparseable `.rs` files, unmatched `test-cases/`/`fixtures/` files, and untraced `.rs` files expand to their owning crate unfiltered (or full workspace if unowned). Tracked deleted Cargo files (from a diff, `--changed-file`, or Node `changedFiles`) trigger their fallback scope too: deleted library `.rs` files (including under `fixtures/` or `test-cases/`) expand to the owning crate plus transitive workspace dependents; deleted files under a package's `tests/` directory stay scoped to that package; deleted files still referenced by `include_str!`, `include_bytes!`, `include!`, or manifest-relative fixture paths select each reading package (plus transitive dependents when read outside `tests/`, bounded for unlisted crates by configured dependents, dependency overrides, and workspace binaries) in addition to any fixture or crate rebuild fallback. Unrelated deleted files such as `README.md` or `tests/*.rs` do not trigger dependent rebuilds merely because the package has a build script.
- **Unit tests are not proof:** a changed source file's own `#[cfg(test)]` tests never count as tracing it. In a package with a selectable `--test` target, neither do other `--lib` or `--bin` tests of that package. Such a file widens to its package. A file that a binary uses also widens when that package has integration tests and none was traced, because they can run the binary without naming the file. A binary of another package adds that package's integration tests instead. A changed integration test or test-only module is its own proof when it holds a test. A test-only file without one, or one that replaces a module of a library or binary in tests, proves neither itself nor the file that declares it, so a filter that matches no test is never the whole plan. That holds for a replacing file with a test of its own too, also when an integration test mounts it with `#[path]`. A function counts as a possible test when an attribute could make it one: `#[rstest]` and `#[cfg_attr(unix, test)]` could, `#[rustfmt::skip]`, `#[cfg_attr(unix, allow(dead_code))]` and `#[cfg_attr(coverage_nightly, coverage(off))]` could not. A file that a library or binary also builds is source even when a test mounts it with `#[path]`, and the mounting test counts like a unit test. That includes every file a conditional module can stand for: same-name `mod` declarations with different `#[path]` files, and each literal `#[cfg_attr(…, path = "…")]`. A module or `include!` that only `cfg(test)` compiles, also inside an `impl` or `trait` method, is not part of the build. `fallback_reason` says which case applied.
- **Conditional modules:** a path through a module with several files, such as `engine::clock` with a default file and a `cfg_attr` path, links to each of them, also from other packages. A plan is as narrow as before when the default file changes, the one read when no `cfg_attr` applies. A change to another of the files, such as one that only `cfg(test)` takes, or to any file of a module declared twice, selects the same users and also widens to its package. When one of two same-name modules is written inline, the separate file is the default one, and a change to the file that holds the inline module selects the users of both. A module can also be declared again in a file that the first one takes in with `include!`, directly or through another `include!`. The declaration outside the included file is then the default one, and a change to the other source selects the same users and widens to its package. Imports of the same name, also several under different `cfg`s, are followed as well. When `mod paths;` and `pub use self::posix as paths;` stand under different `cfg`s, the module is the default source, and a change to `posix.rs` selects the same users and widens to its package. A change to the file with the import selects them too. A glob import, such as `pub use self::unix::*;`, that brings in another `paths` is followed when a build can lack the declared module: its `mod` is under a `cfg`, its file starts with `#![cfg(…)]`, or an `include!`d file declares it. A module that every build has hides the glob's one, so nothing is added. Both kinds of import are also followed when they stand in an `include!`d file, also through a glob import of the including module and by their bare name in the including file. One form is not followed, and a change to what it imports can miss the tests of other packages: a glob import beside a conditional type or import of the same name, such as `#[cfg(windows)] pub use self::windows::paths;`. To have it followed, name the import in the file that declares the other one: `#[cfg(unix)] pub use self::unix::paths;`.
- **Re-exports:** a path through `use` or `pub use` (renamed, grouped, glob, conditional or from another workspace package) links the test to each file holding one of them, so changing the re-exporting file selects it. These added links only add tests. A file reached only through them still widens to its package, and a test reached only through them stands in for no other: when a binary of its package uses the file, the other integration tests of that package are selected too.
- **Unchanged uncertain files:** after any change, an unchanged file with an unresolved fixture read, an include Cargo cannot resolve, a macro call it cannot judge, or (for a test module or helper) a parse failure still selects the tests of its package and dependents. `fallback_reason` names the file, the condition and the line; a shadowed macro or a missing include may have no line. To stop the widening, rewrite that place statically: read saved files through a literal `fixtures/` or `test-cases/` path, and replace the opaque macro or include with ordinary code.
- **Benchmark-only files:** files reached only from `[[bench]]` targets without `test = true` or Cargo-discovered `benches/` entries never run under `cargo test` or `cargo nextest` and stop forcing fallback, both when changed and when unchanged with macros or file reads that cannot be judged. The plan still lists the changed file in `changed_files` and emits `cargo-bench-skipped` (on stderr for `--format paths` and `--format commands`). A file compiled or read by a test, library, binary, example or build script keeps normal selection and fallback, even when a reference survives deletion. A `[[bench]]` target with `test = true` in `Cargo.toml`, a configuration that runs all targets (`all: true` or a matching `fullSuiteTriggers` entry), and a workspace with an unreadable `Cargo.toml` keep their existing behavior. When a test, test helper, library or binary cannot be parsed, nobody can tell whether it reads the benchmark. Benchmark files then stay in scope until that file parses again. With `unaccountedChangedFilesFallback: true`, benchmark-only files count as accounted and do not trigger the full suite.
- **Unlisted packages:** If no test traces a changed file under `test-cases/` or `fixtures/` (any extension) or a deleted `.rs` file, the planner selects the whole configured suite. A changed `.rs` file also selects the suite if the package or any transitive dependent has a binary (`[[bin]]`, `src/main.rs` or an automatic `src/bin` file), or if a dependency override (`[patch]`, `[replace]` or `.cargo/config` paths or patches) can hide dependents. The only exception is positive test-only evidence: a test target or `#[cfg(test)]` module reaches the file, and no product target or build script statically reads or embeds it. Absence from the product module tree is not evidence, so a `.rs` file nobody declares still widens.
- **Uncertain files in unlisted packages:** Even when the file did not change, a dependency override or an untraced fixture selects the suite, except for a file with that positive test-only evidence outside `test-cases/` and `fixtures/`. When none of these conditions applies, only listed transitive dependents are selected. `fallback_reason` identifies the owning crate for uncertain inputs. To plan the package’s own tests, add it to `tests.rust.packages`.
- **Shared files:** a `.rs` file several packages compile, for example through `#[path]`, counts for each of them.
- **Programmatic N-API parity:** `testsPlan({ framework: "cargo", ... })` returns camelCase equivalents including `executionTargets`, `fallbackTriggered`, and `fallbackReason`. Each Cargo `TestExecutionTarget` has `runner: "cargo"`. Its `baseCommand` identifies Nextest or Cargo test.
