# `tests` command reference

## When to use

When a tsconfig sets `moduleSuffixes`, run the plan for the actual changed
file. Jest and Vitest plans keep both the compiler choice and the result
without suffixes. For example, with `[".ios", ".native", ""]`, a change to
`index.ts` can select the same test as a change to `index.native.ts`.
Use `resolve-check` to verify the compiler choice. The plan does not infer
extra platforms from Jest preset names.

For declared Vitest/Playwright deadlines, use
`no-mistakes check --root . --include-runner-config-deadlines --json`.
The optional `runnerConfigDeadlines` report uses explicit runner config lists
and their visible-file glob expansion. It distinguishes unrequested, prepared,
and failed configs, and absent/known/unknown case, hook and fixture slots.
Absence is not an SDK default; unknown evidence is not a finite-budget proof.
Opaque roots retain a failure diagnostic, while aliases without mutation proof
retain uncertainty. Ordinary findings and errors are unchanged. Node callers
use `check({ includeRunnerConfigDeadlines: true })` or the same option on an
`analyzeProject()` check report. See the
[evidence contract](docs/cli/check.md#declared-runner-config-evidence).
This does not enforce runtime registrations or a universal timeout cap.

Use `tests plan` for all test selection — it is the preferred replacement for
`dependents --test` in all repos, with or without a `testPlan:` block in
`.no-mistakes.yml`. With no matching environment, Playwright's default groups
are `direct`, then `coverage`, then `dependencies`. Every other framework uses
`direct`, then `dependencies`, and rejects a `coverage` group. A configured
environment can omit `coverage` and can add limits and global-config triggers.
It also handles diff/deleted-file and lockfile cases that `dependents --test` misses.

Use `tests why` when you need to explain which dependency path connects a
changed file to a selected test. Use `tests impact` when you have a fixed set
of changed files and only need impacted test paths with no environment or group
config applied. Use `tests targets` when the test file is already known and
you need its runner command.

Inspect JSON `warnings` for `test-config-fallback` when unresolved Vitest
setup adds tests to a plan or impact report. The diagnostic identifies the
expression and suggests a static rewrite. In generic plans, `--include-glob`
limits this diagnostic to setup fallbacks that contribute a matching test.

For a Vitest `exclude` or `includeSource` warning, check `fallback_triggered`
before expanding the run. A test already selected by the same config with
no project filter and no possible importers can stay targeted. If the test
runs only under a named project, the planner still recommends the full suite.
Keep the warning for strict config checks.

When `jest-callback-scope` appears, compare the returned settings with
`jest --listTests --config <config>`. A readable callback can narrow the
default matches. Both runners fall back if a statement before the return
can change or expose a returned setting, or if the planner cannot rule
that out. Check aliases, containing objects and helpers, including helpers
passed to other functions. Keep the returned settings separate from that
work. Unrelated logging, environment loading and plugin setup can stay.

### Storybook browser tests

Import `storybookTest` from `@storybook/addon-vitest/vitest-plugin` and call it
in the project’s `plugins` array. The planner reads `.storybook/main.*` or the
directory passed as `configDir`. Story strings and object entries with
`directory` and optional `files` resolve from that directory. `titlePrefix`
changes display names only. Resolve a relative `test.dir` from the runner
working directory and `test.exclude` patterns from that discovery directory.
If one exclusion is computed, check the warning. Literal exclusions still apply.

When the plan warns about Storybook patterns or tags, run the browser project
without file filters. Keep patterns literal to make the list readable. A
file with a skipped story can still contain runnable stories. Declare the
addon call directly or in conditional arrays, logical expressions or spreads.
If any branch can omit the addon, the planner also keeps ordinary `include`
matches or Vitest's defaults when omitted. Other plugin calls such as `react()`
can appear alongside the addon or in the other branch. The planner warns
about an unreadable imported plugin list in a branch or spread when the
import traces to the Storybook addon or the list appears beside a visible
`storybookTest()` call. Inline the list to expose
the addon calls. In `configDir`, use `process.cwd()` alone,
in a template string or with Node's `resolve` or `join` for paths relative to
the planned command. A namespace call or wrapper can hide the options.
Declare stories in the initial list. If a list is incomplete, the plan warns
and keeps both readable stories and the project's explicit `include` matches.
The hidden-story check includes both `--entrypoint file` and
`--entrypoint file#symbol`. A selected test without dependents can keep a
targeted plan. If a second Storybook project has an unreadable story list,
keep the fallback for a story selected only in the first project.
Config directory names such as `[ui]` match literally.

Storybook ignores MDX globs in main. If the addon can be absent, list any
ordinary MDX tests in the Vitest project's own `include`. A guaranteed addon
in a merged or inherited plugin array keeps Storybook active on every branch.

If `Storybook test tags` warns or fails a strict plan, check the story and
preview default exports. Replace imported or re-exported metadata with a
local object. Replace unresolved spreads and computed keys with explicit
properties and use a literal `tags` array. A local `export { meta as default }`
is readable. When parsing a story fails, as it can for Svelte and Vue,
the plan warns about a filter only if the source mentions `tags`.
With `testPlan.unresolvedConfig: error`, an unreadable Storybook pattern or
tag filter can now fail the command. Check the meta, story exports and
preview default export for tags. Component props named `tags` are ignored.

## Wide plans

All frameworks and the combined plan recommend running the full suite
above 50% of scoped test files by default. One of one and two of two
trigger the recommendation. Exactly half keeps the detailed plan.

- Use `--full-suite-threshold 75%` for a share or `--full-suite-threshold 200` for a count.
- Use `--full-suite-threshold off` to disable the file threshold; `--report-size-limit` still applies.
- For `testsPlan()` or a batched report, set `fullSuiteThreshold` to `"75%"`, `200` or `"off"`.

Use `--report-size-limit 500000` or `reportSizeLimit: 500000` for a smaller
report budget. The file threshold applies first. The size check counts UTF-16
units in the requested CLI format including its final newline, or in each
native JSON plan before Node converts keys. The default is Node’s maximum
string length (536,870,888). Equality keeps the details. Counting stops on
overflow, so the recommendation reports a lower bound and can itself exceed
the budget. Disable both limits with `--full-suite-threshold off --report-size-limit off`
or `fullSuiteThreshold: "off", reportSizeLimit: "off"` to require details.

Pass the generated runner arguments through unchanged. A file in
`checks[].files` can have a different spelling in `command` because a runner
interprets its argument as a glob or regular expression. Check warnings for
`vitest-substring-filter` and `playwright-suffix-filter` (stderr with
`--format commands`). Vitest can match another path containing the filter
relative to its working directory. Playwright can match a nested file with
the same path suffix. Keep Bun’s leading `./` to select a literal file
even across projects sharing a config.

For scripts using Node’s `execFile` or `execFileSync`, the default
`maxBuffer` is 1,048,576 bytes. Raise it or leave room for multibyte text.
For `--format commands` and paths passed to runners, check `getconf ARG_MAX`
(typically 1,048,576 bytes on macOS or 2,097,152 on Linux). Allow for the
environment, other arguments and per-argument limits.

Check `fallback_triggered` and `fallback_reason` (Node uses camel case) before
reading the test list. Run the full suite when instructed, even though the
list is empty. Paths and commands exit with an error for this result.
Selection limits still apply before the output threshold. Edge and resource
warnings remain available after compaction. Generate plans for `tests audit`,
`tests why --plan` and `tests graph` with both limits off. These
readers reject a compacted full-suite recommendation with the recommendation
and regeneration hint.

A compacted full-suite recommendation omits `unaccounted_changed_files`. A
selection that already exceeds the file threshold skips unaccounted accounting,
so the plan can lack the warnings `runner-environment-unaccounted`,
`typescript-config-unaccounted` and `unaccounted-change` produced by that step.
Warnings produced while analyzing the input, such as .NET copied-file warnings,
remain after file-threshold compaction. Report-size compaction removes all
three warning types. Use `--full-suite-threshold off --report-size-limit off`
to verify which changes the selection accounts for.

## `tests plan`

Select tests to run from changed files, diffs, and configured environments.

```sh
# Changed-file selection (preferred)
no-mistakes tests plan vitest --changed-file src/utils.mts --format paths
no-mistakes tests plan playwright --changed-file web/app/users/page.tsx --format paths
no-mistakes tests plan python --changed-file app/users.py --format paths
no-mistakes tests plan go --changed-file pkg/ping.go --format commands
no-mistakes tests plan cargo --changed-file app/src/lib.rs --format commands
no-mistakes tests plan rails --changed-file app/models/user.rb --format paths
no-mistakes tests plan php --changed-file app/Http/Controllers/UserController.php --format commands
no-mistakes tests plan java --changed-file src/main/java/com/example/User.java --format commands
no-mistakes tests plan kotlin --changed-file src/main/kotlin/com/example/User.kt --format commands
no-mistakes tests plan elixir --changed-file lib/my_app/user.ex --format commands
no-mistakes tests plan dart --changed-file lib/user.dart --format commands
no-mistakes tests plan jest --changed-file src/value.ts --format commands

# Diff-based (from git)
no-mistakes tests plan vitest --base origin/main --format json
no-mistakes tests plan vitest --from-git-diff origin/main...HEAD --format json

# Named environment (from .no-mistakes.yml testPlan)
no-mistakes tests plan vitest --environment prePush --changed-file src/api.mts --format paths
```

For Go modules configured in `tests.go.modules`, pass the embedded file to
`tests plan go --changed-file store/queries/Get.sql`. To see which source
or test files embed it, run
`no-mistakes dependents store/queries/Get.sql --root . --relationship resource`.

For Vitest and Jest, inspect `warnings` for `dynamic-resource-path` at a
factory-free `mock` or `doMock` call when changing an adjacent `__mocks__`
file or its module. Run the named test or its consumers explicitly if the
path depends on runtime data. The plan adds no edge for an unknown path
and does not expand the suite for it. Use a literal, a local constant, or
a conditional with literal alternatives. A partially dynamic conditional
keeps its known edges and still warns. The plan follows named value exports,
star re-exports with one provider, and chains of constant aliases in the
caller or forwarding module back to `vitest` or `@jest/globals`. Resolve
competing stars with an explicit named export. If a wrapper such as
`identity(vi)` hides the runner,
export the imported value directly to make its identity clear.

Computed filesystem reads (`dynamic-resource-path`, `dynamic-resource-pattern`,
`dynamic-resource-cwd`) warn only when the change reaches that test or helper,
never on unrelated plans, and never trigger the full suite by themselves. When a
plan reaches more than three call sites of the same kind, they are grouped into
one warning naming the first three `file:line` locations (pass `--format explain`
or `--full-warning-files` to list all of them). To resolve a warning, switch to
a static path or declare explicit trigger files under
`testPlan.<framework>.fullSuiteTriggers` using `paths` with `tests` (for
specific test files/globs) or `targets` (for runner projects):

```yaml
testPlan:
  vitest:
    fullSuiteTriggers:
      - name: palette-readers
        paths: [palette.txt]
        tests: [qa/color.test.mts, qa/helper.test.mts]
```

For Vitest 4 and 5, `test.typecheck.enabled: true` adds the project's
`typecheck.include` matches to ordinary targets after `typecheck.exclude`.
The defaults match `**/*.{test,spec}-d.?(c|m)[jt]s?(x)` and exclude
`**/node_modules/**` and `**/.git/**`. Specifying patterns alone leaves
type checking opt-in. Inline projects inherit root type checking with
`extends: true` or by default in Vitest 5. Set `extends: false` to opt out.
Policy `include` replaces runtime patterns only. Policy `exclude` also filters
type tests. Use a literal boolean for `typecheck.enabled` to avoid a
`vitest-suite-unresolved` warning.

Runner selection is applied to test endpoints before impact traversal:
Vitest plans terminate only at Vitest-owned tests and Playwright plans only at
Playwright-owned tests. Configured Vitest/Playwright project globs are closed
and authoritative; generic filename fallback runs only when that runner has no
recovered projects. Non-code dependencies still count—static Markdown or
workflow resources referenced by a Vitest test remain valid impact paths.

An empty named-framework plan carries `unconfigured-test-runner` when the
requested runner is not configured, another runner is, and planner discovery
finds neither tests nor runner configuration it could plan from. Read the
warning's message for the requested and configured runners, then configure the
missing `tests.<runner>` section (`tests.rust` for Cargo) or rerun with a
configured runner. The warning is not emitted when the requested runner is
configured, no runner is configured, planner discovery is inconclusive or the
plan already falls back, or discovery finds tests or runner configuration even
though the current change selects none.

Key flags:

- `--changed-file <FILE>` — explicit changed file path; repeatable.
- `--changed-files <FILE>` — path to a file containing one changed path per line.
- `--base <REF>` / `--head <REF>` — compute changed files from a git diff.
  For a directory `main` change, check the importing file’s effective
  `paths` and `baseUrl`, including inherited settings and nested overrides.
  Compare directory imports with imports by package name. A resolved root
  export must exist at both revisions to shield the latter. Check configured
  triggers separately. They still match the changed manifest.
  For pnpm, inspect `selected_tests[].reasons[].path[0]` for the changed
  peer when only a resolved peer suffix differs and a workspace directly
  resolves the old or new peer version. Check the carrying package's
  imports when neither version matches or the patch hash changes. If a
  top-level peer version changes only in the suffix, compare the two
  snapshot dependency maps. An unchanged pin keeps the carrier in scope.
  Also required as `--base <pre-change revision>` when changed files include
  dependency manifests or lockfiles. Without it, the plan does not invent old
  package versions. JSON then includes
  `incomplete: [{ kind: "dependency-baseline-missing", files: [...] }]`
  (`incomplete` on `testsPlan()`; import `TestPlanIncompleteness`).
  `dotnet-dependency-no-baseline` uses that same kind for `.csproj`,
  `Directory.Packages.props`, and NuGet lockfiles.
  `swift-manifest-no-baseline` and `swift-resolved-no-baseline` use it for
  `Package.swift` and `Package.resolved`. Without a usable baseline, matching
  `fullSuiteTriggers` still apply to all these Swift and .NET files.
  A deleted Swift manifest selects the full suite when a trigger matches.
  Otherwise native fallback selects its package tests. Without a matching
  trigger, a non-deleted `Package.swift` without a baseline still seeds its own
  package tests and downstream local packages that depend on it while keeping
  `dependency-baseline-missing` (global fallback remains opt-in). If the
  fallback reason says the selection exceeded the threshold, use
  `--full-suite-threshold off` to see the selected files.
  Supply `--base` for dependency analysis even if that trigger selected tests.
  Static C# and Swift file-read calls (and static path/reader helpers) add
  `resource` edges so tests reading changed source or markup files stay in
  `selected_tests` even without a project reference.
  For C# readers, check the positions in `[InlineData]`, `[TestCase]` and
  `[DataRow]`, including non-string values. Named helper arguments, literal
  string defaults and `params` path segments can supply the path. For XML,
  use a local `XmlDocument` instance or construct it at the call site.
  For Swift, check the helper's target dependencies and the path label on
  the actual read, including `Data(contentsOf:)` inside `String(data:encoding:)`
  and the corresponding `NSData` and `NSString` initializers.
  `fallback_triggered: true` is not completeness. A dynamic Vitest
  `setupFiles` fallback can still select only that project's tests.
  Example: only `package.json`, `tooling/package.json`, and `pnpm-lock.yaml`
  change, bumping `fixture-analyzer`. `app` has a dynamic setup, so the plan
  selects `app/app.test.ts` and marks those three files incomplete. The same
  command with `--base` at the committed pre-upgrade revision drops the marker
  and also selects `tooling/direct.test.ts` (package → test) and
  `tooling/indirect.test.ts` (package → `tooling/helper.ts` → test). Do not
  infer a base, and do not expect the missing baseline to select the full suite.
- For `uv.lock`, `poetry.lock` and `composer.lock`, inspect each
  `package-dependency-untraceable` warning even if tests were selected.
  Python matches normalized distribution names against dotted import prefixes.
  Composer uses declared autoload namespaces (PSR-4 and PSR-0, including
  function/constant imports and qualified calls/constant reads; PSR-0 prefixes
  match underscore-separated classes with or without a trailing `_`) and links
  local PHP function and constant helpers (imports, qualified calls/reads, and
  global fallbacks). A matching file that reaches no configured test warns with
  `package-dependency-untraceable` even if other files do. For long file lists,
  warnings in `tests plan` and `impacted-checks` show five sorted paths and the
  remaining count. Add `--full-warning-files` for every path in JSON. Pass
  `fullWarningFiles: true` to `testsPlan()`, `impactedChecks()` or their
  `analyzeProject()` reports for the same result in Node. Repeat the same
  `no-mistakes tests plan` query with `--format explain` in place of `--json`
  or the previous format to list every path. Neither
  reads installed packages. Gaps for these lockfiles (unmatched packages,
  missing baselines, malformed revisions) do not trigger
  `globalConfigFallback`; run the affected suite or set
  `unaccountedChangedFilesFallback: true` in the runner's test plan
  environment to cover them. Non-owning runners still emit
  `unaccounted-change` unless the owning runner is configured and planned in
  the same request (or the plan already warns for the file).
- `--from-git-diff <BASE...HEAD>` — single-argument sugar for `--base`/`--head`.
  The lookup is `git -c core.quotePath=true diff --relative -M --unified=3
  --no-color --no-ext-diff --no-textconv --src-prefix=a/ --dst-prefix=b/
  <base>...<head>`. `git diff --relative --name-status -z <base>...<head>`
  runs only when `--diff`, `--diff-stdin`, or `--diff-command` is also set
  (three-dot only — bare `<base>` and `<base>...` both default head to `HEAD`;
  two-dot `<base>..<head>` is rejected since it compares a different baseline).
  Conflicts with `--base`/`--head`.
- `--diff <FILE>` / `--diff-stdin` / `--diff-command <CMD>` — supply a diff
  directly.
- `--entrypoint <FILE>` — treat a file as the root regardless of changes.
- Generic plans require `--symbols` for `--entrypoint file#export`.
  Named framework plans warn and skip symbol traversal with or without
  `--symbols`. Use `tests impact --symbols` for a symbol node.
  `unsupported-entrypoint-symbol` means the framework plan skipped symbol
  traversal. It says nothing about whether the file exports that name.
- `--environment <NAME>` — pick an env group from `testPlan.environments`.
- `--include-glob <GLOB>` — for configured framework plans, scope discovered
  tests before planning. Use this when CI runs one package slice: limits,
  fallback selection, group accounting, and execution targets then describe
  only that slice.
- `--configuration <NAME[,NAME]>` — the Angular configuration(s) `ng test`
  runs with (also on `impacted-checks`; Node `configuration`). Each
  `@angular/build:unit-test` target overlays them on its options, else its
  `defaultConfiguration`. Its `buildTarget` (`::development` when omitted) then
  picks the build, whose own configuration or `defaultConfiguration` picks the
  one `fileReplacements` array that run uses, a later array replacing an
  earlier one. Changing a replacement file selects the tests that import the
  original file, only in specs of the project that owns that run, and never
  through an array of a second build. `angular-config-unreadable` and
  `angular-build-unresolved` warnings mean a manifest cannot be read or a build
  cannot be resolved; the plan then keeps the ordinary selection and, for an
  unresolved build, every array of the build target it names. Specs outside an
  Angular unit-test run (Karma, Jest, a Vitest config of their own) get none of
  this.
- For Swift and .NET, use `selected_tests[].targets[].runner_args` (Node
  `selectedTests[].targets[].runnerArgs`) as supplied. A filtered file has
  `full_suite: false` and a Swift Testing or XCTest regex or VSTest `FullyQualifiedName~`
  expression. When `full_suite` is true, keep the wider command and read
  `full_suite_reason` (Node `fullSuite`, `fullSuiteReason`). Legacy plans
  may omit both fields. The `kind: "support"` marker describes helpers.
  Keep support files in the plan when scheduling targets. A directly changed
  helper can also select runnable tests that depend on it. Implicit .NET
  discovery includes all compile members. Use `--entrypoint` to trace a
  helper to its dependent tests. When MSBuild is unavailable, allow for
  extra local candidates from unevaluated imports, and for linked files a
  proven include list names even when they sit outside the project. A skipped
  import warns with its path and reason. When SDK defaults are known
  to apply, their members do not stay merely speculative when such widening
  also names them, and memberships preserved for uncertain removals still
  contribute their project reference scopes. Swift uses the manifest target
  path.
- In detailed plans, check `unaccounted_changed_files` (Node `unaccountedChangedFiles`) for
  changes with no selected test or reason. For a disk read, map the asset
  under `testPlan.dotnet.fullSuiteTriggers` with an entry such as
  `{ name: pages, paths: ["src/*.xaml"], targets: [Views] }`.
  To run every eligible test for remaining gaps, set
  `testPlan.dotnet.environments.ci.unaccountedChangedFilesFallback: true`
  and use `--environment ci`. Replace `dotnet` with the requested framework.
  Filters still apply, limits do not. Inspect `fallback_reason` and the
  `unaccounted` group for the cause and extra picks.
  - `runner-environment-unaccounted` appears on Vitest and Bun plans when a
    root `.env`, `.env.local`, `.env.test`, or `.env.test.local` file is
    unaccounted (omitted when `unaccountedChangedFilesFallback` is enabled,
    `--direct-test-owner` is set, or a test accounts for the file). Run the
    affected suite or enable `unaccountedChangedFilesFallback`.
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
- Check `groups[].truncated` before trusting a limited plan. Compare
  `selected_count` with `candidate_count` (Node `selectedCount` and
  `candidateCount`). For `test-plan-group-truncated`, raise or remove the
  group or plan cap if CI requires all eligible tests. Check this even when
  fallback is false.
- `--limit-percent <N>` / `--limit-files <N>` — override `testPlan` limits.
- `--global-config-fallback true|false` — run the full suite when a global
  config file changes (package.json, tsconfig.json, etc.) or when a lockfile
  diff cannot be parsed; does not trigger for ordinary source files that happen
  to have no test dependents.
- `--format paths|json|compact-json|commands|explain|markdown|md` — `paths`
  for shell substitution, `json` for agents, `compact-json` for opt-in compact
  JSON v1 (`compactVersion: 1`), `commands` for runnable invocations,
  `explain` for deterministic changed-file inventory (including files with no
  selected tests), confidence, dependency-path, edge provenance, fallback, and
  warning output, and `markdown` (alias `md`) for a rendered summary.
- `--direct-test-owner` — requires a framework; selects changed framework-owned
  tests plus only tests one reverse canonical graph edge away, with normal
  execution targets. It bypasses test-plan groups, environment include/exclude,
  limits, sampling, fallback, and explicit entrypoint traversal. Do not combine
  it with `--entrypoint`, limit, or global fallback overrides; use `tests impact`
  for an explicit entrypoint query. Canonical graph warnings are still reported
  when dynamic resource calls, or globs that cannot be parsed, could make
  reverse ownership incomplete. .NET
  incomplete-project warnings are reported in this mode too.

`fullSuiteTriggers.projects` can scope a configured trigger to runner projects:

```yaml
projects:
  database-resources:
    root: .
testPlan:
  vitest:
    fullSuiteTriggers:
      projects:
        database-resources:
          paths: ["migrations/**/*.sql", "!migrations/archive/**"]
          targets: [database]
```

Here `database` is a Vitest project name. A match selects only tests owned by
that target, reports `configured-trigger`, and does not mark the plan as a
fallback. Environment filters and limits run afterward. Legacy `true` and path
list entries remain broad fallbacks. Trigger paths are ordered: later `!`
patterns exclude earlier matches and later positive patterns can re-include.

For an `unaccounted-change` warning about a Prisma schema, SQL migration,
SQL object definition or package test script, add the relevant paths to the owning project's trigger.
If a setup step applies `db/views/*.sql`, include that path in the trigger.
Pass `--base HEAD` with a working-tree edit or supply a unified diff to
detect removed definitions even when the file still exists. With `--diff`,
`--diff-stdin` or `--diff-command` and no `--head`, the planner uses the
checkout and the patch. Check both sides for parse errors.
For example, use `paths: ["db/**/*.prisma", "db/migrations/**/*.sql", "package.json"]`
only if that project uses all three inputs. Supply `--base HEAD` for a working
tree edit to compare `scripts.test`. The trigger matches the manifest path,
so it can also select tests for other manifest edits.

If the matching changed file is a discovered test, a structured target trigger
does not expand by default. The changed test and tests that depend on it still
run through normal graph selection. Add `includeChangedTests: true` only to a
structured trigger that intentionally expands from changed tests. Legacy
full-suite trigger behavior is unchanged.

Revision and inline-diff plans compare the root `.no-mistakes` config and
`.no-mistakes/` fragments semantically per framework, so formatting-only edits
and unrelated framework changes do not invalidate the selected framework.
Changed-file-only input and unreadable old configuration fail open to the
normal global-config fallback.

CI path filters for config-dependent validation should include the four root
config filenames and `.no-mistakes/**`, so edits to fragments run those jobs.
See the [split-config migration guide](docs/migrations/split-no-mistakes-config.md)
for a filter example and for replacing direct config readers with the merged
declared view.

When a Playwright setup spec changes, `tests plan` without a framework and
`tests impact` keep possible consumers at low confidence if the prerequisite
name or dependency list cannot be read statically. The report warns with
`playwright-project-dependency-unresolved`. Projects without dependencies
stay out of this expansion.
A spec shared by two projects can pull in dependents of either project,
even when only one project runs the changed prerequisite.

For Playwright, a changed Next.js page selects specs that navigate to it — including
specs whose navigation path interpolates an unresolvable value (e.g.
`` `/user/${userId}` `` or `'/user/' + id`), which matches the page's dynamic
`[param]` segment.

For a change to a literal local Next.js redirect or rewrite, run
`no-mistakes tests plan playwright --changed-file next.config.ts`. Look in the
coverage group for specs that visit a mapped source. Their path starts at the
config with `via: ["route"]`. Use the destination page as the changed file when
you also need specs that visit it directly.

Node API: `testsPlan(options)`.

JSON plans and `testsPlan()` results expose `changed_files`, the complete
sorted, deduplicated, root-relative inventory prepared by the same invocation.
It is available even when `selected_tests` is empty and retains deleted paths
plus both sides of detected renames and copies. They also expose `inventory`
(`scope`, `total_files`/`totalFiles`, `skipped_files`/`skippedFiles`, `sources`,
and `projects`) showing the files analyzed by the planner; when `projects` are
configured, the graph is bounded by `projects.<name>.{root,include,exclude}`,
`filesystem.skipDirectories` (single names or relative paths), active runner
configs/framework roots, and what those seeds load transitively: every literal
import form, including `import x = require("./file")`, and each script named by a
literal `new URL("./file", import.meta.url)`, such as a worker. In a
Playwright plan, a `type: server` project that declares `routes` contributes
only files matched by those route globs or by a backend route glob active in
the planned graph. An HTTP backend glob applies only when backend prefixes
activate HTTP edge construction, while a `route-consistency` backend glob is
active independently because route references still use it. Changed server files
outside their static import closure do not seed the graph or emit
`playwright-backend-unreachable`. If a closure file cannot be read, warning
eligibility falls back to the project scope. Other existing, non-skipped
`--changed-file` inputs outside that exception, and all entrypoints, also seed
the graph, including their transitive static imports, even when they are
outside the listed roots.

In a TypeScript/JavaScript workspace, omit `tsconfig` so `tests plan` follows
the nearest ancestor config whose `files`, `include`, and `exclude` cover each
importing file; if none covers it, the nearest valid ancestor config is used. Passing
`tsconfig` deliberately forces a single config for the whole plan.

Read a plan by group: `direct` holds changed tests and tests one import hop
away; `dependencies` holds multi-hop and resource paths. Run every group the
plan lists (Playwright plans can also carry `coverage` and `sample`).

A Vitest or Playwright plan follows only the names a file imports from a pure
barrel, a file that does nothing but re-export. This includes components: a
page that renders `Button` from `@/ui` is not selected when only `Modal`
changes. When a sibling's tests are selected, look for one of these:

- A namespace import or `require()` of the barrel.
- An `import()` of the barrel. Vitest plans always count it. Playwright plans
  count it only when a name it reads is unknown or not re-exported, a name is
  called as a method of the module, the importing file has a computed load, or a
  changed module can act while it loads.
- Code of its own in the barrel.
- An `export * as Name` in the barrel: a page that imports `Name` is selected for
  every component behind it.
- A sibling that can act while it loads, because the page loads it too. Only
  imports with names, functions, types, and variables set to a function or a
  plain value do not count. A top-level call such as `register(...)` or
  `forwardRef(...)`, a class, an `enum`, an assignment such as
  `Button.displayName = "Button"`, and an import without names, such as
  `import "./modal.css"`, do. So does a changed stylesheet and, in a Playwright
  plan, a changed `.json` file. To narrow the plan, import the component from its
  own file.

A Playwright plan applies the last point only to components that the page
renders. For another export with top-level effects, such as an API client, list
the file under `testPlan.playwright.fullSuiteTriggers`.

A plan from `--diff` or `--base` also compares a changed component with its old
version. It keeps the pages of the siblings when the patch adds or removes an
import or drops top-level code, and also when the component is new. With
`--changed-file` and no diff, a plan sees only the current file, so it does not
select those pages, although such a change can affect them. Use `--diff` or
`--base` for it.

For a test that needs the real module, use a literal path with
`vi.importActual` or `jest.requireActual`. The graph recognizes the runner
globals and named imports from `vitest` or `@jest/globals`, including renamed
imports. Check the receiver for a shadowing local binding if a test is missing.

For Vitest, a `dependencies` reason through a pure barrel can name the
selected re-export as `file#export`. Use `tests why` to inspect a narrowed
path. Namespace imports, dynamic imports, literal `vi.importActual` or
`vi.importMock` calls, and module initialization keep file-level selection.
For an initialization path, look for static runtime imports, workspace
re-exports, or a module-scope `await import()` or `require()` of a local
file or workspace package. Check both the TypeScript alias and the
workspace entry when they resolve to different files. Check for imported
assets, file reads and immediately invoked functions, including
`.call` and `.apply`. An immediate call inside a deferred loader runs
when the loader is called.
Supply a unified diff to compare the previous initializer and the order
of static runtime loads. Unchanged re-exports keep literal edits narrow.
Check for module-level construction when tracing an instance field import.
For exported factories, check dynamic asset imports in instance fields
and auto-accessors of the classes they construct. A
returned loader runs when invoked. Check awaited promise callbacks for
loads during initialization. Check value exports in the patch if
an unchanged import may have become type-only. When a module appears
twice, check which import loads it first relative to other re-exports.
An empty re-export may disappear during TypeScript transformation.
With only `--changed-file`, the planner sees the current file. An `import type` can explain a change to the imported
type. A lazy workspace loader and a closed literal such as
`{ warm: ['amber'] }` select their own consumers through a pure barrel.

### Vitest setup dependency tracing

Write `setupFiles` and `globalSetup` as literal paths that resolve, so the
planner can trace setup changes; otherwise it falls back as described below,
and the plan is less precise.

`tests plan vitest` and `testsPlan()` statically trace each project's effective
`setupFiles` and `globalSetup`, including their ordinary import/re-export
closure. A changed setup dependency selects only tests owned by that Vitest
project. Inline projects inherit root setup by default on Vitest 5 and later.
The planner also assumes inheritance when it cannot determine the version.
On Vitest 4 and earlier, set `extends: true` to inherit root setup.
Set `extends: false` to keep setup independent on any version.
If the value is unknown, the planner keeps possible root setup and module
dependencies so a change to one still selects the project. A string config
in `test.projects` is likewise independent of its referencing config. A static
inline `extends: './vite.config.js'` inherits the referenced config's setup
fields before local values. Explicit values replace inherited fields and `[]`
clears them.
Use a literal path or package name for `test.runner` and
`test.snapshotEnvironment`. For `test.environment`, use a relative path
or the suffix of a `vitest-environment-*` package. These modules and their
imports select the owning tests through `vitest-setup`. A project with
`extends: true` inherits each option unless it supplies its own value.
A built-in environment replaces an inherited custom one. Runner names
such as `vitest`, `test`, `benchmark` and `default` resolve as packages.
If a conditional spread could set a module option, the plan warns and
keeps literal module paths from the spread as possible dependencies, even
when they point outside the project root. Put a literal after the spread to settle that option.

For supported inline objects, nested `test` owns `setupFiles` and
`globalSetup`; same-named outer fields are ignored regardless of direct or
static-spread declaration order.
Workspace configs may export projects directly or through
`defineWorkspace([...])`. Without `tests.vitest.configs`, root
`vitest.workspace.*` and `vitest.projects.*` files, including `.json`, are
discovered by default. Config globs include suffixes such as
`vitest.config.unit.ts` and `vite.config.e2e.js`.
When a root workspace/project-array source exists, it takes precedence over a
sibling default `vitest.config.*`; list the config in the workspace to include
it as a project.
Exact folder project strings remain folders rather than resolving an `index`
module. CommonJS workspace files may use direct literal
`module.exports = require('./projects.cjs')`; chained or dynamic requires stay
unsupported.
`defineWorkspace` is static through named ESM imports, ESM namespaces, or a
direct `require('vitest/config')` namespace; ESM defaults and CommonJS
`.default` members remain unsupported dynamic forms.

Dynamic or unresolved setup declarations emit `vitest-setup-dynamic` or
`vitest-setup-unresolved` warnings. An unavailable static inline config
`extends` emits `vitest-config-extends-unresolved`. If relevant, planning safely selects the
known owner scope (or the discovered Vitest framework set if no owner is known)
and sets `fallback_triggered` without relying on `globalConfigFallback`. Its
bounded helper closure follows ordinary static imports/re-exports and literal
CommonJS `require(...)` or `require.resolve(...)` dependencies, retaining
edits and deletions as owner triggers. Static CommonJS bindings support direct
members, destructured aliases, and named `module.exports = { ... }` values;
computed or non-literal forms are not followed.

### Vitest config forms

Configs are read without running them. These forms are read, also through a
`const`, an import or a re-export, and with `satisfies` or `as`:

- an object, `defineConfig(...)` or `defineProject(...)`;
- `mergeConfig(a, b)`, nested in any order. As in Vite, `include`, `exclude`,
  `setupFiles`, `globalSetup` and `projects` are joined, and for other fields the
  later config wins;
- a function, async function or arrow function, with or without
  `({ mode, command })`, that has one `return`;
- `baseConfig(env)` where `baseConfig` is such a function;
- a spread of a local or imported object.

`module.exports = ...` accepts the same forms. Anything else that can select
tests gives the `test-config-fallback` warning "Cannot determine all Vitest
projects" with the config and line, and `check` lists the config under
`incomplete` for the rules that need its projects:

- a config from a package outside the repository, or from a call that builds it,
  such as `createBase({ environment: 'jsdom' })`. A function in the repository is
  followed. An object with config fields that is passed to an outside function,
  as in `withPreset({ test: { ... } })`, is read, and is still reported when the
  call is only a part of the config. When a function in the repository gets such an
  object, the object is read and the config is always reported, because the function
  can add a shared base. Export `mergeConfig(base, { ... })` instead. An exported config such as
  `export default createConfig({ environment: 'jsdom' })` stays planned with its
  `--config`, for every test that Vitest's default `include` matches below it.
  So does a package config that is not read, when another entry of `projects` or
  of `tests.vitest.configs` is read;
- a callback with more than one `return`, or whose `include`, `exclude`,
  `projects`, `setupFiles`, `globalSetup`, `name` or `root` reads `mode` or
  another parameter;
- a spread or computed key that is not read and can set one of those fields. In
  `{ ...packageConfig, test: { ... } }` that field is `root`; a `root` written
  after the spread settles it. Vitest resolves the `root` of an inline entry of
  `projects` against this one, so such an entry is reported too, also with a relative
  `root` such as `'.'`. Only an absolute `root` in the entry settles it: `__dirname`,
  `import.meta.dirname` or `fileURLToPath(new URL('./', import.meta.url))`;
- an `include` list that spreads an unread list, or that another module exports and
  then changes, also when that module imported the list itself. The same holds for a list
  that a statement in the config or in a `vitest.workspace.*` or `vitest.projects.*` file
  changes, and for a change through an object, in the config or in the module that exports
  the object: `groups.unit.include.push('...')` with `test: { ...groups.unit }`. Changes to
  fields that select no tests, such as `shared.coverage.reporter`, `shared.env.CI` or
  `shared.reporters`, are fine.
  `...configDefaults.include` from `vitest/config` and spreads of local or imported
  static lists are read;
- a list of `projects` that another module exports and then changes, as in
  `projects.push({ ... })`, also inside an exported object;
- a `root` other than a literal, `__dirname`, or a path below the config's own
  folder built with `path.resolve`, `path.join` or
  `fileURLToPath(new URL('./client', import.meta.url))`. `process.cwd()` is not read;
- a config or array that a later statement may change, such as
  `config.test.include.push(...)`, `delete config.test.exclude` or
  `tune(config)`, also in the module of an imported `projects` entry, and
  `base.include = [...]` when the config spreads `base`. Writes to fields that do not select tests, such as
  `config.test.reporters`, and `console` or `JSON` calls are fine. So are calls that
  only give a `const` its value, such as `configDefaults.exclude.concat([...])` or
  an imported helper, but not `const count = include.push(...)`, at the top level or
  in a callback. So are
  statements that only use `process`, `__dirname`, `__filename`, Node's `path` and
  `url` modules, or a `const` string, number or path, such as
  `process.env.TZ = 'UTC'` or `dotenv.config({ path: path.resolve(__dirname, '.env') })`.
  An imported constant is not among them: a `repoRoot` from `./paths` that is used
  both in such a statement and in `setupFiles` or `root` makes the config
  incomplete. Declare the constant in the config, or build the path from
  `__dirname`.

The parts that were read still apply, also the ones of a partly read `extends` base.
When `include` or `root` is not read, a plan
also keeps every test that Vitest's default `include` matches below the config's
folder. The same holds when a part that can add
`include` patterns or projects is not read: an argument of `mergeConfig` in any
position, a call around the config, a part of an `extends` base, or an entry of
`projects` next to one that is read. Such a part can also set `root`, unless a later
argument of `mergeConfig` sets it.

An unread `root` can be any folder. So a test that no project matches, and that
Playwright does not certainly own, is planned when it matches a pattern of the config
below any folder: `checks/**/*.check.ts` also selects `client/checks/cart.check.ts`.
Without a read `include`, those are Vitest's default patterns. Only an `exclude`
pattern that starts with `**/` leaves such a test out. The plan can be too broad, and
a command can name only tests that its config does not run. Vitest then exits 1; add
`--passWithNoTests` to accept that. Two kinds of tests can still be missed: a test that
only an unread `include` pattern matches, such as `*.check.ts`, and one that another
project already matches.
`tests impact` adds these tests only for a change to a setup file of the config, or to a
file that the setup file imports, and only the ones with a usual test name such as
`*.test.ts`. Write `root` in a form that is read to get an exact result.

Rules and integration suites judge only the
patterns that were read, and none when `root` was not read, so a test that only the
default `include` matches gets no finding. The exception is a plain
object or `defineConfig(() => ({ ... }))`: with an unread `root` it is still judged as
if the config's own folder were the root, and it is reported. A parameter in another field, such as `define`,
`test.env` or `test.retry`, changes nothing, also inside an entry of `projects`.
An `exclude` entry that is not
read, such as a list from a package, only keeps the selection broader. An `exclude`
list that a later statement changes, in the config or in a module that exports the list,
is reported: `const excluded = ['a/**']; excluded.push('b/**')`. The plan
does not apply that list, and rules judge no test of the project. It makes no
difference whether the config spreads the list or names it, as in `exclude: excluded`.
A call that is not known to leave the list alone, such as `excluded.forEach(...)`, counts
as a change. `Object.freeze(excluded)` does not.

For `tests plan`, a fallback caused by an unresolved runner declaration prints
its location, expression, and a static rewrite on stderr and in
`--format explain`. Set `testPlan.unresolvedConfig: error` in config or pass
`--unresolved-config error` to fail the plan. The default `warn` returns the
conservative plan. For a Vitest config that is not fully read, `error` fails
`tests plan vitest` and `impacted-checks` whatever files changed.

A `playwright-storage-state-unresolved` warning means a changed storage
file may miss its readers. This warning is advisory even with
`unresolvedConfig: error`. Use a literal or an imported Node
`path.join(__dirname, "auth.json")` with literal segments. Run the project
if a changed file could supply the dynamic state.

A `playwright-project-missing` warning means a selected command targets an
explicit `tests.playwright.projects.<name>` policy that is provably absent from
the target's own statically read Playwright runner config — or from every
statically read Playwright runner config when the target names none (including
a fully read config with no `projects` key). The command stays unchanged.
Declare the project in the runner config, or remove or rename the mapping.
Partial or dynamic project lists (spreads, function calls, environment
conditions, or opaque names) and unread configs among the checked config(s)
emit no warning. The warning is advisory (printed on stderr for `--format
commands` and `--format paths`), never triggers full-suite fallback, never
counts as incomplete evidence, never fails `--unresolved-config error`, and
never changes the exit code.

Treat `test-config-fallback` for an unresolved Playwright project list as
incomplete selection, even when the plan is empty. Check the reported config
and replace opaque spreads such as `...makeProjects("desktop")` with literal
project entries. If a spread can replace a profile, declare that profile after
the spread. For named reports, export the literal config directly or pass it
to the imported Playwright `defineConfig` as its only argument. Single-config
`check` rules follow wrapper factory chains to literal `projects` options, and
read-only validator calls whose local or relative-imported bodies do not write to
or escape the config do not invalidate it. Check that
an imported default export resolves before relying on the selection.
Replace factories that push into arrays or conditionally
return different lists with a single static array. For dependency queries, look for
`unresolved-playwright-projects` in JSON `diagnostics`.

A named project factory can come through one unambiguous `export *`. A
value-looking re-export of a name declared only by an erased TypeScript type
or interface does not shadow that star export. An ambient `declare global`
variable does not create a module-local runtime binding, so it does not shadow
the star export either. A runtime, merged, or unresolved local name still
shadows it.

For Playwright and Vitest factories, check for reassignment of the object
that supplies the project list. In this Playwright example, reading
`settings.projects` can trigger `test-config-fallback` even though both
arrays are literal.

```ts
let settings = { projects: [{ name: "desktop" }] };
settings = { projects: [{ name: "mobile" }] };
function projects() {
  return settings.projects;
}
export default { projects: projects() };
```

Use a single stable binding for the intended list or inline
`projects: [{ name: "mobile" }]`. Rerun `tests plan playwright` with the
same changed files and check the warning and selected projects.

For a Playwright `unsupported method or accessor for testDir` diagnostic,
replace the effective getter, setter, or method with a string property such
as `testDir: "mobile"`. A run-all environment still needs this directory.
An explicit directory on every project bypasses a root accessor. With an
empty project list or any inheriting project, provide a literal root directory.

For an unresolved dynamic `testDir`, replace the expression with a string.
Put the directory after any opaque spread. Otherwise the CLI plan can exit
with code 2 and the Node `testsPlan()` promise can reject.

For `tests impact`, a malformed or unavailable optional Vitest config does not
block unrelated native test impact. A successfully prepared Vitest config is
still strict: discovery errors such as invalid include patterns are returned.

Resolved setup edges use `via: ["vitest-setup"]`; optional aligned
`via_details` records `{ type: "vitest-setup", field: "setupFiles" |
"globalSetup" | "runner" | "environment" | "snapshotEnvironment" | "poolOptions.workers" | "cloudflareTest" }`. `tests why` and `tests graph` expose the same structured
`detail`.

#### Vitest aliases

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

### Rails mixins

`ruby-mixin-unresolved` points to the first computed `include` or `prepend`
argument in each file, such as `include helper_for(:x)`. The plan keeps known
dependencies and does not widen selection for this warning. It can miss tests
that use constants supplied by the unknown module. Pass a module constant
directly or run the affected app's tests.

### Symfony services

With `tests.php.framework: symfony`, run
`no-mistakes tests plan php --root . --changed-file config/services.yaml --format json`.
Check `warnings` before relying on an empty plan. Inspect registrations with
`no-mistakes dependencies config/services.yaml --root . --format json`.

Each `tests.php.apps` root contributes `config/services.yaml` and
`config/services_test.yaml` (or `.yml`). The analyzer follows literal relative
YAML imports within the configured inventory and includes `when@test`.
Both `type: yaml` and `type: yml` work. For a missing optional file, use
`ignore_errors: true` or `ignore_errors: not_found`. An existing file outside
the inventory still produces a warning.
It keeps both base and test definitions. Other environments and custom
kernel loading logic are outside this scope.

Use literal PHP class names in `class:` or as service IDs, including IDs with
a list of constructor arguments. Empty sections and null options are ignored.
A PSR-4 namespace ending in a backslash can register a relative directory
with `resource:`.
Use a relative path or a list of paths or globs for `exclude:`, relative
to the declaring YAML file. A concrete child inherits the nearest explicit
class through `parent:`, including templates in imported files. Inspect
any file in the parent chain to see the effective child class. Unused
templates, aliases and synthetic services supply no class edge themselves.
Follow imports from each configured app separately. A template under
another app root participates when the importing app loads its YAML.
A failed resolution keeps a valid explicit child class and marks the
child and all reached parent files, including every ambiguous candidate's
ancestors. Check both `warnings` and `fallback_triggered`. In CI, inspect
the dependencies group to distinguish traced tests from fallback picks.
If only another app declares the class, check unreadable PHP in the
registering app before relying on a narrow plan.

Check warnings for missing, ambiguous or cyclic parents, parameterized or
unresolved classes, unreadable PHP files, factories without an explicit class,
stacks and nested `!service` definitions. Other resolvable entries still
contribute edges. Enable `unaccountedChangedFilesFallback` in the PHP
`ci` plan environment and pass `--environment ci` to add the remaining tests
when a changed service file or any YAML it imports has an analysis gap.
Check YAML syntax, the namespace and the configured app roots.
Replace dynamic resources, resource globs or directory imports with explicit
directories for PSR-4 and individual files for imports.

## `tests why`

Explain the dependency path from a changed file to a selected test.

When live analysis finds no path, an unknown test or changed path raises
`not a file`. Check both spellings relative to `--root`. A file Git knows
was deleted is still a valid input. A saved plan uses its own paths, even
after you change checkouts. It records selected tests, so an empty saved
explanation cannot distinguish a typo from an unselected test.

```sh
no-mistakes tests why tests/probe.rs --framework cargo --changed src/lib.rs --format json
no-mistakes tests plan vitest --changed-file src/api.mts --full-suite-threshold off --report-size-limit off --format json > plan.json
no-mistakes tests why tests/users.test.mts --plan plan.json
no-mistakes tests why tests/users.test.mts --changed src/api.mts --format json
```

Key flags:

- `--plan <FILE>` — path to a previously generated `tests plan` JSON file.
- `--changed <FILE>` — changed file to compute the path from (without a prior plan).
- `--format text|json`.

For live Cargo selection, pass `--framework cargo` with `--changed`. Omit
`--tsconfig` and `--plan`. In Node use
`await testsWhy({ framework: "cargo", changed: "src/lib.rs", test: "tests/probe.rs" })`.
Omit `framework` when reading `plan` or `planJson`. A `cargo fallback` edge
indicates widened selection. Read `fallback_reason` (Node `fallbackReason`) on Cargo fallback steps for the planner diagnostic. Planner warnings or incomplete analysis produce
an error with diagnostics. Inspect `tests plan cargo` for the full report.

## `tests impact`

Impacted tests for specific changed files (no `testPlan` config required).

```sh
no-mistakes tests impact src/utils.mts --format paths
```

Pass `--symbols`, then `file#symbol`, to start from an export. A `file#symbol`
entrypoint without `--symbols` is an error.

In native plans, `untraced-deleted-file` means the planner could not determine
which tests used a deleted source, helper, manifest, lockfile or fixture.
The generic `deleted-file` warning only records that the file was removed.
Check the selected targets and fallback scope. Run any affected packages
that are missing, or remove the limit and run the full suite. If the plan
already covers the suite, no extra run is needed.

For `tests impact` and `tests plan --entrypoint`, inspect `warnings` before
treating an empty selection as conclusive. `unknown-changed-file` means that
neither the checkout nor available Git history confirmed the path.
`unresolved-entrypoint-symbol` means the symbol graph has no matching node.
Check the spelling and export name. Keep any selected tests, since deleted
files can still affect them. Paths and commands formats print these warnings
on stderr. The same warnings appear in Node `testsPlan`, `testsImpact` and
their `analyzeProject` reports.

Formats: `json`, `paths`, `commands`, `markdown`, and `md`. Use `tests plan
--format explain` when changed-file provenance needs a human-readable
explanation; `tests impact` does not accept `explain`.

Traversal follows `next/dynamic(() => import('./Foo'))` boundaries (Foo's tests
surface at `medium` confidence). Two opt-in `tests.impact` config knobs refine
output: `alwaysIncludeTests` surfaces suite-excluded stub tests (e.g.
`**/*.mock.test.*`), and `registries` emits a `registry-hint` warning when the
changed file is imported by a registry file (e.g. `auth-gated-code-splitting.mts`).

Node API: `testsImpact(options)`.

For Go, use literal `os.ReadFile`, `os.Open` or `os.ReadDir` paths in
`_test.go` files. Paths start in the package directory. A change under
`testdata/` also selects the package tests with reason `go-testdata`.
For Python, use a file-relative expression such as
`(Path(__file__).parent / "data.json").read_bytes()` or
`open(os.path.join(os.path.dirname(__file__), "data.json"))`.
In detailed Go, Python, Java and PHP plans, check `unaccounted-change` warnings
for inputs that may need a wider run. For example, run the suite if a JUnit
classpath resource appears in these warnings.

With unaccounted fallback off, detailed PHP plans warn about unaccounted
non-PHP files under a `tests/` directory in a configured app, in the same
directory as a discovered test (such as `Tests/FixtureTest.php` or
`src/Foo/FooTest.php`), or matched by the active `testPlan.php` environment's
`include` patterns. Symfony service containers and their YAML imports use
service diagnostics instead. If PHPUnit reads data dynamically outside those
locations, run the affected suite even when the plan is quiet.

For `tests plan java`, a `junit-extension-autodetection` warning names the
service descriptor for a changed provider (including a nested class) or a
changed direct import. This warning does not follow `import static`. The
`paths` and `commands` formats print it to stderr.
Run the suites that load that descriptor. The planner checks configured Java
roots for `junit.jupiter.extensions.autodetection.enabled=true` in
`junit-platform.properties`, literal Gradle `systemProperty` calls and Maven
`systemPropertyVariables`. Any enabled setting in a configured root counts,
even if a sibling module or another task disables discovery. The planner
cannot evaluate dynamic build logic.

In TypeScript and JavaScript, literal runtime filesystem resources (`fs` reads/directories and supported
static glob calls) are part of ordinary test impact, also when the read is
inside a `test()` or hook callback. A plan JSON reason with
`via: ["resource"]` may carry edge-aligned `via_details` containing the
structured `{ type: "resource", consumer_file, call_sites: [{ call_kind,
line }] }` detail. Dynamic paths, patterns, or cwd values are warnings, not
guessed dependencies or implicit fallback triggers.

## `tests comment`

Render a plan JSON as a Markdown PR comment.

```sh
no-mistakes tests comment plan.json
no-mistakes tests comment plan.json --out comment.md
```

Node API: `testsComment(options)`.

## `tests targets`

Resolve the exact runner command for a known test file. `commands` prints
shell-quoted commands, deduped by configured execution target, using the same
project, package, and environment construction as `tests plan`.

```sh
no-mistakes tests targets vitest web/app/users/users.test.ts --format json
no-mistakes tests targets playwright tests/e2e/login.spec.ts --format commands
```

A file without a target has an `unmatched-test` warning instead, and `commands`
then fails. For a `conftest.py` or another Python file without tests, use
`tests plan python --changed-file <file>` to get the tests that use it.

Node API: `testsTargets(options)`.

## `testPlan` configuration

In `.no-mistakes.yml`:

```yaml
testPlan:
  vitest:
    environments:
      pre-push:
        groups:
          - type: direct
          - type: dependencies
        limit:
          percent: 20
          files: 30
        globalConfigFallback: false
      pull-request:
        groups:
          - type: direct
          - type: sample
        limit:
          files: 50
  playwright:
    environments:
      pre-push:
        groups:
          - type: direct
          - type: coverage
        limit:
          percent: 30
```

`fullSuiteTriggers` and `environments` are nested under the framework key
(`vitest` or `playwright`). Environment names default to `pre-push`.

Group types: `direct`, `dependencies`, `sample` — for `vitest`;
`direct`, `dependencies`, `coverage`, `sample` — for `playwright`.
(`coverage` is a Playwright-only group type; vitest does not support it.)
`direct` is changed tests plus tests one reverse import/`TestOf` hop from a
changed file; it runs before `dependencies` so a tight limit cannot drop a
direct importer in favor of a longer markdown or resource path.
Consult [test-plan.md](docs/configuration/test-plan.md)
for the full schema.

## `tests audit`

Use `no-mistakes tests audit --plan audit-plan.json --observations audit-run.json`
to compare a targeted plan with full-suite per-test-file execution observations.
The plan needs a versioned envelope with explicit changed files/symbols and
caller-recorded checkout/source/scope identities matching the observations.
See [the artifact contract and producer recipe](docs/cli/tests-audit.md)
before collecting traces. Whole-suite aggregate coverage is unsupported.
`missed_observed_tests` is positive evidence of missed selection; complete traces
without changed-code hits are investigation candidates. Missing or incomplete
traces remain unknown. No observed misses, and passing test outcomes, never prove
completeness. Async `testsAudit()` and `analyzeProject()` expose the same comparison.

A Cargo plan for a changed file also selects the tests of each package that
compiles the file from another package's folder, or that cannot be proven not to.
`fallback_reason` then says `is also compiled by the package in …` or
`may be compiled by …`.

For Cargo module collisions, compare `tests plan cargo --format commands`
with the command’s output after appending `--list` to its libtest arguments.
Keep `--exact` together with every fully qualified name in that command.
Run separate commands for exact and substring filters because libtest applies
`--exact` to every filter in a command.

To check Cargo feature gating, run `no-mistakes tests plan cargo --root <workspace> --changed-file Cargo.toml --format commands`.
Compare the selected targets with `cargo test --workspace -- --list` in the
workspace. Keep the printed `--features` when running a package in isolation.
Check `cargo-target-unresolved` for missing features. With resolver 2 or 3,
a build dependency alone does not enable the package's normal test targets.
For example, the saved `test-cases/test-plan/cargo-workspace-plan/optional-deps`
fixture selects `enabled` and `explicit`. Strong forwarding through
`image/png` and `hidden/png` enables those gates, while `weak?/png` alone
leaves `disabled` out. Check with `cargo test --offline --test explicit`
when a package feature shares its name with a dependency.
When forwarding depends on a target table, expect a package command without
a named selector so Cargo evaluates the platform conditions.
Use `--include-glob tests/explicit.rs` in `conditional-forward` to select
only the unconditional sibling and keep `--test explicit`.

With `unaccountedChangedFilesFallback` enabled, a proven disabled Cargo entry
stays out of fallback selection. It counts as accounted for only when there are
no known dependents or potential opaque readers. Its warning remains.
Other unaccounted changes still select all eligible tests.

For Cargo plans, inspect `cargo-target-unresolved` warnings before executing
commands: ambiguous helpers or disabled/missing manifest targets intentionally
have empty `targets`. Inspect `cargo-bench-skipped` warnings for changed or
deleted files that belong only to a benchmark target (`[[bench]]` or
Cargo-discovered `benches/` without `test = true`): Cargo test and nextest do
not run those targets, so they stop forcing a full-suite fallback (including
when they hold macros or file reads that cannot be judged), while remaining listed in
`changed_files`. Files compiled or read by tests, libraries, binaries, examples
or build scripts stay in scope even when a reference survives deletion.
`[[bench]]` targets with `test = true`,
configurations that run all targets (`all: true`, matching `fullSuiteTriggers`,
or matching `checks.commands` in `impacted-checks`), and workspaces with an
unreadable `Cargo.toml` keep their existing behavior. A test, test helper,
library or binary that cannot be parsed also keeps benchmark files in scope:
fix its syntax error to restore the skip. Package-wide fallback requires `tests.rust.packages`.
Visible exact external Cargo target entries retain their selected declaring
packages; shared entries can return several deterministic target selectors.
This does not assign neighboring helper files to those packages.

To preserve Vitest's discovery exclusions in literal `test.exclude` arrays,
configure `vitest-default-excludes` with an explicit `options.config`,
`options.files` globs for config factory modules, or both, and run
`no-mistakes check --root . --format json`. The check covers the root config,
inline projects, and `test`-shaped object literals in matched factory modules.
To fix a missing exclusion, add the required string or spread
`configDefaults.exclude` from `vitest/config` to keep the built-in defaults.
When `requiredGlobs` is configured, keep those custom strings in `test.exclude`
alongside the spread defaults.

For source-only Vitest project settings, configure `vitest-project-policy` with
an explicit `config`, `helpers` paths/globs, effective required/forbidden literal
properties, parity pairs, and optional `requiredExcludeGlobs`, then run `no-mistakes check --root . --format json`.
`requiredExcludeGlobs` is empty by default. When set, each literal `test.exclude`
array must contain those exact strings. A missing `exclude` stays silent.
Use `declared.forbiddenValues` to ban particular literal assignments or
`declared.forbidLiteralKinds` to require computed values for selected properties.
These inspect every object literal in config and matched helpers, including
unimported helpers; identifiers, calls, and member expressions remain allowed.
Helper globs select only the prepared visible-file inventory. Declared-only
policies do not report dynamic projects as incomplete. For effective policies,
inspect `incomplete` as well as findings: unresolved values require a static
rewrite. This policy never executes config or discovers additional source files.

### Keyed changes from local trees

Use `changes diff --base-root before --head-root after --config changes.yml`
to produce a schemaVersion 1 categorized report without Git or network access.
Changed paths matched by no category's `paths` (such as ordinary source files)
are recorded in `changedFiles` (omitted when empty), while `unclassified` holds
only paths matched by a category's `paths` that every matching category excluded
or no rule could classify. Pass the report JSON to
`tests plan <framework> --changes ../changes.json` (relative `--changes` paths
resolve against `--root`): `changedFiles` entries route through the import graph
in union with any explicit `--changed-file` or `--base` inputs without
triggering a full-suite fallback, unless an entry cannot be traced without a
baseline (such as a lockfile, manifest, global config, or deleted file without
`--base`). Missing files, invalid/incomplete reports, unknown categories, and
`unclassified` paths select the full suite; inspect `fallback_reason` and
warnings. Matchers use configured test-source globs and literal ID templates.
With `assertPureJsonLoader: true` (user assertion that the loader is pure and
returns parsed JSON unchanged) and an explicit loader call such as
`loadFixture("{id}")`, `attributePaths` narrows selection to reads of changed
fields and keeps any test with uncertain reads or loader uses. A trusted report
can supersede a path trigger marked `supersededByChanges`; without the flag that
trigger is unchanged. See [the shared changes schema](docs/configuration/changes.md) for the shared schema.
The async APIs are `changesDiff(options)` and `testsPlan({ changes, ...options })`.

## JSON asset keys

Use `tests plan --symbols` or `testsPlan({ includeSymbols: true, ...options })`
with a module-level accessor exported directly as a function or arrow. A
`typeof` type query is safe. For a fallback warning, check that the
exported binding owns the catalog read and that all runtime calls use
literal keys.

For an `untraceable catalog namespace` warning, inspect visible value
exports and unresolved cycles. A plain star omits defaults and respects
explicit overrides. A namespace star can expose a default reader. Check
for injected loaders and bare runtime aliases. Trace a `require` parameter
even when every caller passes `String`. A test can replace that global
with a loader. Check both quoted paths and template literals without
substitutions before dismissing a warning. A loader can be the only
dependency on the catalog module. For a shared helper, check the directory
of the loader callback when tracing a relative path. Follow named and
star re-exports to the declaring file. For CommonJS callbacks, check the
path beside the defining module. Follow top-level `module.exports` and
`exports.name` assignments through literal `require` calls or their const
aliases. Track which object `exports` refers to after each assignment.
For chained assignments, identify each receiver before applying writes
from right to left. Trace nested callbacks through the enclosing group.
Check for later replacements and distinguish a Node default import
from an explicit `.default` property read. Check whether a local binding
shadows the helper and whether the reader is visible to the repository.

If the loader maps IDs to aliases, set `keyJoin` to an ordered list of
`{ file, recordKey, select }` steps. Each JSON array maps matching string
fields to the next keys. For wrapped arrays, match the first step against
the array path, record ID, full record path and enclosing object keys.
Keep both sets of aliases unless every reader of a directly wrapped array
can be traced through strict record ID lookups to the accessor argument.
See the [join example](docs/configuration/test-plan.md#json-assets).

For wrapped objects, match the original property name, including any dots.
For a path like `messages.a.detail.text`, both `a` and `detail` could be IDs,
so the planner keeps whole-file selection. For a shorter ambiguous path, check
the first join table for competing keys on the same path, such as both
`messages` and `a` for `{"messages":{"a":{"value":"Sky"}}}`.

Opt in for each repository-relative JSON path whose consumers use keys
independently. Object keys can be nested. Arrays of records use a unique
string field to identify each record, with `id` as the default.

```yaml
testPlan:
  jsonAssets:
    messages/en.json:
      recordKey: id
      accessors: [translate, formatMessage]
```

Pass hunks with `--diff`, `--diff-stdin`, `--diff-command`, or a Git
comparison such as `--from-git-diff`. For explicit diffs, keep the checkout
at one diff endpoint. With Node, use
`await testsPlan({ root, framework: "vitest", diff })`. Without hunks
(including `--changed-file` by itself), the planner uses the whole asset.

Call configured accessors with a literal first argument such as
`translate("login.title")`, or a descriptor such as
`formatMessage({ id: "login.title" })`. The planner follows the callee's
lexical definition or import to a function that reads the catalog. Default
imports and static members of a namespace import follow the same binding.
Named imports can follow unambiguous star re-exports.
Put static imports of the catalog behind named functions listed in
`accessors`. Object keys match a dotted path, the leaf name, and prefixes for
callers that read the enclosing object.

Inspect the `json-asset-key-fallback` warning when the planner cannot trace a
key. Direct catalog access outside its configured functions, computed accessor
arguments, unresolved accessor bindings or namespace exports, opaque module loads such as dynamic
imports of accessor modules, namespace imports used as values, and accessors
passed as callbacks can trigger the warning. The planner also falls back
when code calls or passes a scoped translator, or re-exports a configured
accessor under a different name. A changed or removed key without a recognized
consumer also causes fallback, as do diffs or sources the planner cannot analyze.
Ambiguous checkout endpoints and
additional local edits to a manually listed Git asset also cause fallback.
An asset listed manually alongside an explicit diff may have edits outside
the diff, so the planner uses fallback for that asset.
Fallback uses the same whole-file selection as disabling the policy. Key
selection can only remove tests from that plan. The planner applies group
limits before narrowing and keeps independent selection reasons, including
sample reasons. A formatting-only change or an unused addition contributes
no dependency candidates.

## Rust test bundle downloader

Run `python3 -m unittest discover -v -s .github/scripts -p 'test_download_rust_test_bundle.py'`
with curl installed and loopback enabled. The server binds to `127.0.0.1` on
port 0 so the OS selects a free port. If binding raises `PermissionError`,
rerun in an environment that permits local binds and connections. Keep the
real curl transfer. No external network or GitHub credentials are required.

## Bun and Node

```yaml
tests:
  bun:
    configs: bunfig.toml
  node:
    projects:
      native:
        include: ["native/*.mjs"]
```

Run `no-mistakes tests plan bun --root . --changed-file src/value.js --format commands`
or substitute `node`. The Bun config's `[test]` table supplies `root`, `preload`,
`include` and `exclude`. Without an include, the configured Bun scope uses test
and spec suffixes. Use `[test]` setting `pathIgnorePatterns = ["**/browser/**"]`
to keep browser specs out of Bun plans and impacted checks. Patterns match from
the command working directory even when `root` narrows discovery. Use literal
path segments or whole `**` segments without a leading `./`. Other globs
stay eligible so a broad match cannot drop runnable tests.
Node requires project includes. Use the same framework
names with `testsPlan({ root, framework, changedFiles })`.

Set `compilerOptions.customConditions` in the importing project's tsconfig
to activate additional workspace export conditions, for example `["bun"]`.
Custom conditions apply only when the effective module resolution mode is
`bundler`, `Node16`, or `NodeNext` (including TypeScript 6 defaults when
`moduleResolution` is omitted); legacy modes such as `node10` and `classic`
ignore them. Conditions inherit through `extends`, are replaced by a child
array, and are cleared by `null` or `[]`. A malformed `customConditions` value counts
as unset while the rest of the config still applies.
Use `dependents` on each target to verify ownership.

### Jinja template impact

Include the test and template roots in `tests.python.packages`. For a test in
`tests/test_card.py` that uses `FileSystemLoader(Path(__file__).parent / "pages")`,
run `no-mistakes tests plan python --changed-file tests/pages/card.html --format json`.
Use `--diff` with a saved deletion patch for removed templates. The Node
`testsPlan` API uses the same graph.

The planner recognizes Jinja's `FileSystemLoader` with a positional argument
or `searchpath=`, including literal lists and tuples. Paths can start at
`Path(__file__)` and use `.parent`, `.resolve()`, literal `/` components and
`str()`. It follows statically known paths through local assignments,
same-module helpers and pytest fixtures. It can also trace an imported helper
that constructs its own loader. A loader can search another configured package
or the package root itself. Resources below a search directory can select all
users of that directory, even when they render different template names.

Use `--full-suite-threshold off --report-size-limit off` to check `unaccounted_changed_files` and inspect selection reasons.
Runtime configuration, custom loaders, paths outside configured roots,
cross-module values and complex control flow can leave dependencies unresolved.
The analysis bounds loops and helper calls and does not execute Python or
resolve symlinks. A missing HTML dependency can yield an empty plan without
a fallback warning. Run the relevant pytest suite directly in that case.

### Pytest fixture impact

Set `tests.python.packages` to the package roots that own the tests and
their `conftest.py` files. Run `no-mistakes tests plan python --root .
--changed-file studio/conftest.py --format json` to inspect consumers.
Required parameters follow local and ancestor fixtures, including literal
`name=` aliases. `autouse=True` applies to every test below the `conftest.py` that
belongs to the same `tests.python.packages` entry, not to tests of a nested entry.
`pytest.mark.usefixtures("db")` counts on a function, on a class and in
`pytestmark`. Check `warnings` for `python-fixture-unanalyzable` and fix
the indicated read or syntax error before relying on the selection.

A `conftest.py` is not a planned command, and neither is a helper without tests.
A setup-only `unittest.TestCase` counts as a helper. Plan a change to its
module to find the subclasses that use it. A `test*` method, a `runTest` method
or a base that may supply tests keeps the file in the plan. A case can define,
assign or inherit `runTest`. If a helper only defines a plain zero-argument
`runTest` or directly imports that function, pass its path to
`tests targets python <helper> --format commands`. It exits 2 and reports
that the file holds no tests. Use `tests plan python --changed-file <helper>` to find
tests that use it. Uncertain imports keep their command. Use a direct import
for a shared base. If the project import is ambiguous or unreadable, the
planner keeps the subclass as a possible test.
There are two exceptions. Below a folder whose pytest configuration mentions
`python_functions` or `python_classes`, a helper stays a test: any function there
can be one. Where that configuration mentions `doctest`, such as `addopts =
--doctest-modules`, a helper or `conftest.py` with `>>>` examples is a test too. A
`--doctest-modules` given only on the command line is not seen: put it in
`addopts`.

When nothing traced uses the file, the plan falls back to the tests of its package.
`include`, `exclude` and `--include-glob` choose the tests to run: a changed
helper that they leave out still causes the fallback for the tests in scope. Name
a helper that generates tests at run time `test_*.py`, so the planner keeps it unless it finds only a setup case.

The plan also falls back when the changed file is, or is imported by, a
`conftest.py` whose users are not all known (`fallback_triggered` is `true`, and
`fallback_reason` names that file). It then runs the tests of both packages.
To get a narrower plan, change what hides them:

- in the `conftest.py`: a `pytest_*` hook that it defines or imports by name,
  `pytest_plugins`, a statement or call that runs at import time, a fixture under
  `if`, or an unknown decorator such as `pytest_asyncio.fixture`. Move them to a
  `conftest.py` of their own folder.
- a fixture that no test asks for: delete it if it is unused. When a plugin asks
  for it by name, such as `django_db_setup`, `event_loop`, `celery_config` or
  `vcr_config`, keep it and move the other fixtures to the `conftest.py` of a
  folder below.
- a fixture imported into it, or an imported function whose decorator is not
  `pytest.fixture` itself, such as a re-exported `fixture`: define it there instead.
  The result of a call, such as `reset = make_reset()`, counts as one when any
  module creates a fixture inside a function. Exception: the call is missed in a
  module outside the `tests` folders that never says `fixture`, because its factory
  is in another file. Make that call in the `conftest.py` itself.
- a module with a `pytest_*` hook, which every test may use: import less in it.
- `usefixtures` in the pytest configuration, which concerns every `conftest.py`: put
  the mark on the tests.
- a fixture name that is not a string literal, in `usefixtures`,
  `getfixturevalue`, `name=` or `autouse=`: write the literal. A module-level
  test can also start with `value = request.getfixturevalue(key)` after an
  optional docstring. With `@pytest.mark.parametrize("key", ["a", "b"])`,
  only providers of the possible names remain uncertain for that lookup.
  The test may carry only `parametrize` and `skipif` decorators. Each
  `parametrize` must have exactly two positional arguments and no keywords.
  A `skipif` alias is safe only when its assignment is the sole module binding
  for that name. Other decorators, indirect parameters and computed choices
  leave every provider uncertain.
- `usefixtures` kept in a variable or in `pytest.param`, or a base class whose
  tests take fixtures: put the mark or the parameters on the tests.

Limit: a call in a class body of a `conftest.py`, such as `class Settings: db =
connect()`, does not count as a call at import time, because declarative classes
make such calls too. Write it at module level when every test depends on it.

### Python runner

For a Django service with `service/tests/test_message.py` and
`service/settings.py`, set the runner for the configured packages.

```yaml
tests:
  python:
    packages: [service]
    runner: django
    settingsModule: settings
```

Run `no-mistakes tests targets python service/tests/test_message.py --format commands`.
The target runs `python -m django test tests.test_message --settings=settings`
in `service`. Use `packages: ["."]` for a root project. Set `runner: pytest`
or `runner: unittest` to select those runners explicitly. The same config
applies to `testsPlan` and `testsTargets` in Node.

With no runner the command stays unchanged. For `python-django-runner`,
check which runner initializes Django. An inferred unittest command warns even
when pytest is configured. For pytest, the warning checks ancestor pytest
configuration and `conftest.py` files for `DJANGO_SETTINGS_MODULE`,
`pytest-django` or `pytest_django`. It also recognizes `--ds=config.settings.test`
in pytest `addopts`, including `[tool.pytest.ini_options]` in `pyproject.toml`,
and calls to `django.setup()` or `settings.configure()` with settings imported
from `django.conf`. Comments and dependency declarations alone do not suppress
the warning. In pytest options, `-p no:django` disables pytest-django even with
`--ds` or `DJANGO_SETTINGS_MODULE`. An unreadable ancestor `conftest.py` can
produce a `python-django-setup` notice. The CLI still prints the command and exits successfully.

### Python import roots

For a change to package setup, run `tests plan python --changed-file shop/__init__.py`.
Use `dependencies tests/test_calc.py --depth 1` to inspect the initializer
edges for absolute and relative imports. Literal `pytest_plugins` names are
imports too. Check import warnings for any missing first-party targets.
Pytest can also load plugins through `addopts -p`. An unreadable option list
can leave collection uncertain, so check the plan warnings.

A change that reaches a package initializer above a collected test,
`conftest.py` or an early plugin can run the configured package's fallback
tests, including unrelated tests. This protects tests that execute the
initializer during collection without importing it in their source.

`import shop.pricing` is looked up from the repository root and from the import
roots of each `tests.python.packages` entry, the importer's own entry first:

- the entry itself, unless it has an `__init__.py`;
- its `src/` folder, unless that has an `__init__.py`;
- the folder that holds the entry or its outermost `__init__.py` package.

So `["."]`, `["src", "tests"]` and `["src/shop", "tests"]` all work for a `src/`
layout. In a monorepo, list each service and library folder, such as
`["libs/core", "services/api"]`; `"."` alone does not make `services/api` a root.

Use a literal dotted target with `unittest.mock.patch`, `mock.patch`,
`patch.dict`, the pytest `monkeypatch` fixture's `setattr` or `delattr`, or
`importlib.import_module`. For relative names, pass a literal package as in
`import_module(".pricing", "shop")`. The longest matching project module supplies the
dependency. For pytest-mock, pass `mocker`, `class_mocker`, `module_mocker`,
`package_mocker` or `session_mocker` to a test or fixture. Helpers can forward
these receivers. Use `patch("shop.pricing.price")`, `patch.dict("shop.pricing.CACHE")`
or `patch.multiple("shop.pricing", price=5)` on them.
For either `mocker` or `monkeypatch`, return or yield the parameter directly,
including inside `with`, `try` or `if`. Lookup starts on the test class and its
bases, then checks the module and each enclosing `conftest.py` from nearest
to farthest. This order also applies inside fixtures. A parameter with the
fixture's own name requests the next definition out. Use an imported base
such as `base.PriceBase` directly. For a fresh receiver, yield
`pytest.MonkeyPatch()` or yield `mp` inside
`with pytest.MonkeyPatch.context() as mp:`. If a factory hides the base,
declare the class directly or run the package tests. An autouse fixture can store the receiver on `self` or `cls`
and clear it after `yield`. If a wrapper obscures the receiver, return the
parameter directly or run the package tests. Use bound aliases such as `p = mocker.patch` or
`remove = monkeypatch.delattr`. Reassignment replaces the binding. For
`mocker.patch.object` and `mocker.spy`, import the target object explicitly.
If its origin is unclear, check `python-import-unresolved` warnings and run
the package tests.
The `monkeypatch` receiver stays recognized through helper arguments
and nested `context()` receivers, and a local re-export of `patch` keeps patch
semantics. A project fixture with the same name can supply a different object,
so import its dependencies explicitly. Direct dictionary literals, names bound
to them and `os.environ` are mapping arguments to `patch.dict`. Other computed
arguments may be strings and can produce a warning. A missing child of a proven
local package warns once per file for pytest patch receivers and re-exported `patch` calls,
not for direct `patch`, `patch.dict` or `import_module` calls. For
`patch.object`, import the object explicitly. Its attribute
name is not a module. For a computed target, run the package tests or replace
the expression with a literal. Use a Flask or FastAPI app or router constructed
from a framework import for HTTP decorators such as `@app.patch("/items/{id}")`.
The app can come from a resolved project import such as `from shop.app import app`.
If a factory with setup steps or a passed-in app prevents proving the receiver,
the planner warns instead of adding a speculative route. Run the package tests
to cover callers that the graph could miss.

For `subprocess.run`, `call`, `check_call`, `check_output` and `Popen`, pass
an inline list or tuple such as `[sys.executable, "-m", "shop.price"]`.
Interpreter options such as `-u`, `-B`, `-W ignore` and `-X dev` can precede
the module or script. The plan follows all matching configured modules and
package entry points because a child can change its import path. A literal
`cwd` adds a module search directory and sets the base for a literal `.py`
script. Relative working directories are tried from the repository root and
each configured package. Without `cwd`, use a script path relative to the
package. A path anchored at `__file__` stays relative to the source file.

For `python-import-unresolved`, replace a computed `-m` target with a literal
dotted name. If a local module or script matches only by path suffix, check
`cwd` and add any folder named in the warning to `tests.python.packages`.
Run the package tests if the launch cannot be resolved.

`python-import-unresolved` means the graph may miss an import or reference.
Use the message to choose a fix.

- If several files match or a folder is outside the configured packages, list
  the folder the message names or qualify the import.
- If conditional imports bind one name to different providers, use distinct
  aliases or establish one binding on every path.
- If a star import cannot be resolved or the provider computes `__all__`,
  import the required names explicitly.
- If deeply nested or repeated calls exhaust analysis during import, move
  the global imports to module scope.
- If a production module without pytest markers fails to parse, fix its syntax.
  The file alone gets this warning and its ancestor pytest fixtures keep their
  known consumers. An unparseable file that mentions fixtures, hooks, or tests
  (such as a pytest plugin) keeps its ancestor pytest fixtures uncertain, and
  graph queries still report the parse warning.

It also names `from config import settings` when the entry `backend` has a
`config.py` and any file writes `backend.something`: the entry then counts as a
package, and `config` can be a library. Write `from backend.config import settings`
in every file.

Every `tests plan`, with or without a framework, and `impacted-checks` have it in
`warnings`, and print it on stderr for `--format paths` and `--format commands`:
read stderr before you trust such a list. `tests why`, `dependents` and other
commands always print it on stderr.

A single name such as `import redis` never links to a `redis.py` in another
entry. A name of the standard library, such as `email.utils`, is not reported
when a folder outside the importer's has the same name.

## Kotlin Multiplatform

For `tests plan kotlin` and `tests targets kotlin`, point each configured
package at the directory containing its `build.gradle.kts`. Direct
`kotlin { jvm() }` and `kotlin { jvm("desktop") }` declarations select
`jvmTest` and `desktopTest` respectively. For `src/commonTest`, a dynamic
name or multiple JVM targets leave the task unresolved. Check the build
before running the retained `test` command when `kotlin-task-unresolved`
appears in the report or on stderr.

### Go test visibility

Use `dependencies web/web.go --depth 1 --format json` to inspect direct
Go edges. Production files cannot reach test declarations through
`go-ref`, `go-import` or `go-implements`. Test helpers are visible to tests
in their directory.
