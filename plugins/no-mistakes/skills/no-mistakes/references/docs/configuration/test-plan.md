# Test Plan Configuration

`testPlan` controls `no-mistakes tests plan`. The Vitest `dependencies` group
uses [export-level barrel tracing](../cli/tests-plan.md#vitest-barrel-tracing)
to keep unrelated barrel consumers out of the plan.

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
```

Environment names default to `pre-push`. `prePush` and `pre_push` are accepted
where supported by the parser.

Group types:

- `direct` — changed tests (`via: self`) plus tests one reverse import-family
  or same-directory `TestOf` hop from a changed file. Import-family edges are
  `import`, `type-import`, `dynamic-import`, `require`, `require-resolve`,
  and `workspace`. Native module/namespace fan-out (`dotnet-using`,
  `swift-import`) stays in `dependencies`. This group runs first so a
  percent/file limit cannot evict a direct importer in favor of a longer
  `dependencies` path.
- `dependencies` — remaining graph-reachable tests, including multi-hop
  imports and markdown/resource/route/http/queue hops.
- `coverage` — Playwright selector/route/layout coverage (Playwright only).
- `sample` — remaining discovered tests, used to fill leftover budget.

Global full-suite fallback is explicit opt-in through config or
`--global-config-fallback true`.

## Planner scope

`tests plan` bounds its dependency graph by configuration rather than indexing
every git-tracked file:

- `filesystem.skipDirectories` — excludes matching directory names and
  repository-relative paths (e.g. `backend/migrations`) from discovery, resource
  candidates, and graph construction.
- `projects.<name>.{root, include, exclude}` — when any project is configured,
  only files matching configured projects (plus runner-discovered tests,
  Vitest setups, explicit framework-scope roots, explicit inputs, and their
  transitive static import closure) enter the graph. A non-empty `include` that
  matches zero files emits `project-include-empty` and keeps the graph bounded.
- `tests.<framework>.*` and runner configs — bound test discovery and native or
  Playwright framework roots.
- `testPlan.<framework>.environments.<env>.{include, exclude}` — bounds the
  discovered tests seeded for that framework plan.

When `projects` is empty, `tests plan` uses the non-skipped repository discovery
universe (`inventory.scope: "repository"`). When `projects` is non-empty,
`ci.workflowDirs` and `ci.actionDirs` (`.github/workflows`, `.github/actions`)
are only graphed when covered by a declared project or an explicit input; when a
valid baseline is available, each untraced changed JS/TS dependency in
`package.json` or a lockfile (excluding covered pnpm transitive probes) emits its
own `package-dependency-untraceable` warning. See [`tests plan`](../cli/tests-plan.md#planner-scope-and-inventory)
for the `inventory` JSON schema and native/baseline warning details.

Configuration loading validates environment and legacy trigger globs. A legacy
project trigger must name a project declared at the root. An environment or
group percentage limit accepts a number from 0 to 100 or a string such as
`"25%"`.

Configuration loading rejects unrecognized framework names such as
`testPlan.custom`. Move the settings under the supported framework key for
the runner. Configure standalone validation commands under `checks.commands`.

## Unresolved runner config

Set the repository-wide policy under `testPlan`.

```yaml
testPlan:
  unresolvedConfig: error
```

When the changed files trigger an unresolved runner-config fallback, the default
`warn` keeps the conservative plan, sets `fallback_triggered: true` and
`fallback_reason` (including for Playwright matcher fallbacks), records a
`test-config-fallback` warning, and prints the declaration, its location, and a
static rewrite. Under the same condition, `error` fails the command.
This covers relevant Vitest setup and config `extends`
declarations, and unsupported Playwright `testMatch` or `testIgnore`
expressions for projects represented in the plan. An explicit Playwright
include policy supplies its own matchers.

For example, suppose the `browser` project calls a function to compute
`testMatch` and the `safe` project uses a literal glob. With
`--unresolved-config error`, changing only `safe/example.spec.ts` can select
that spec without a fallback. Changing `browser/example.spec.ts` fails the
plan. With the default `warn`, the latter plan keeps the browser spec and
reports `test-config-fallback`.

Unresolved Playwright project lists and
[Vitest configs that are not fully read](../../tests.md#vitest-config-forms) are a
config-wide fallback: they trigger this policy whenever the graph cannot
establish the complete project scope, even if the known projects select no tests
and even when only unrelated files changed. With
`testPlan.unresolvedConfig: error`, `tests plan` and `impacted-checks` can
therefore start to fail for such a config, whatever files changed.

Override the policy for one `tests plan` run with `--unresolved-config warn|error`
or the Node `unresolvedConfig` option. [`impacted-checks`](../cli/impacted-checks.md)
(and Node `impactedChecks()`) also inherit `testPlan.unresolvedConfig` from
configuration with no per-call override. For project-scoped fallbacks (Vitest
setup/`extends` and Playwright `testMatch`/`testIgnore`), they apply `warn` or
`error` only when the changed files trigger that fallback. For config-wide
Playwright and Vitest project fallbacks, any non-generic `impacted-checks` or
`impactedChecks()` run fails under `testPlan.unresolvedConfig: error`, even for
unrelated changed files. Pass `--generic-only` (`genericOnly: true`) to bypass
test-framework planning and report only matching `checks.commands` entries. For
whole-project checks that cover other selected commands, configure
[`supersedes`](../cli/impacted-checks.md#how-it-works) to keep one
command and combine its matched files. `globalConfigFallback` controls broader
full-suite triggers independently.

A dynamic Playwright `storageState` dependency produces a
`playwright-storage-state-unresolved` warning. Check changed `.json` and
extensionless files for top-level `cookies`, `origins` or `credentials` keys.
Only those files, deleted or unreadable candidates, and invalid JSON trigger
this fallback. A unified diff triggers it when either rebuilt side has a
top-level state key. Nested keys do not qualify. When the sides cannot be
rebuilt, a diff removing a state key triggers it. Files with no extension
whose text does not start with `{`, such as scripts, are skipped. The planner
excludes `package.json`, recognized lockfiles and `tsconfig` or `jsconfig`
JSON configs. The warning stays advisory in error mode. Use a literal or a
Node path join on the config directory to make the dependency visible.

### Migrating Playwright configs for static project selection

Keep the root `projects` array and any effective `testDir` values statically
readable so `tests plan` and `impacted-checks` do not fall back on unrelated
changes:

- **Computed root keys:** replace computed property names on the exported
  config with static keys.

  ```ts
  // Before: computed key `[extra]` can replace `projects` or `testDir`
  const extra = process.env.EXTRA_KEY || "workers";
  export default {
    projects: [{ name: "browser", testDir: "browser" }],
    [extra]: 1,
  };

  // After: static property name keeps project selection deterministic
  export default {
    projects: [{ name: "browser", testDir: "browser" }],
    workers: process.env.CI ? 2 : 1,
  };
  ```

- **Opaque spreads without a `projects` list:** add an explicit inline
  `projects` array after opaque spreads (or list explicit projects with literal
  `testDir` values).

  ```ts
  // Before: opaque spread with no explicit `projects` array
  export default {
    ...getSharedConfig(),
    testDir: "browser",
  };

  // After: explicit `projects` array after the spread
  export default {
    ...getSharedConfig(),
    testDir: "browser",
    projects: [{ name: "browser", testDir: "browser" }],
  };
  ```

- **Conditional `use`, `name`, `testDir`, or call expressions:** avoid wrapper
  calls around the exported config and conditional root spreads that toggle
  `use`, `name`, or `testDir`; place conditional values inside explicit project
  properties instead.

  ```ts
  // Before: wrapper call + conditional root spread with `testDir`, `use`, and `name`
  export default withDefaults({
    projects: [{ name: "browser" }],
    ...(process.env.CI
      ? { testDir: "browser", use: { baseURL: "http://127.0.0.1:3000" } }
      : { name: "local" }),
  });

  // After: `defineConfig` with explicit project `testDir` and conditional `use.baseURL`
  import { defineConfig } from "@playwright/test";

  export default defineConfig({
    testDir: "browser",
    projects: [
      {
        name: "browser",
        testDir: "browser",
        use: {
          baseURL: process.env.CI ? "http://127.0.0.1:3000" : "http://127.0.0.1:3001",
        },
      },
    ],
  });
  ```

## Unaccounted changes

An environment with `unaccountedChangedFilesFallback: true` selects every
eligible test when any changed path lacks both a direct selection and a
reason. This overrides group and environment budgets while respecting
include and exclude filters and the requested slice. The plan records
`fallback_triggered`, explains why in `fallback_reason` and groups additional
picks under `unaccounted`. Generic and direct-owner plans bypass environment
policy. The default is off because unrelated files can also lack an edge.

For known resources, a named trigger can connect a path pattern to the
projects that read it and avoid a wider fallback.

## Named triggers

Prefer a list of named triggers when the matching paths are not owned by a
real top-level `projects:` entry. Paths are repository-relative. Empty
`targets` and `tests` is a framework-wide fallback for those paths:

```yaml
testPlan:
  vitest:
    fullSuiteTriggers:
      - name: postgres-resources
        paths:
          - db/schema.sql
          - db/migrations/**
        targets:
          - backend
      - name: palette-readers
        paths:
          - palette.txt
        tests:
          - qa/color.test.mts
          - qa/helper.test.mts
      - name: root-config
        paths:
          - package.json
          - vitest.config.ts
```

Use `tests` (repository-relative test paths or globs, ordered with `!`
exclusions like `paths`) when a test or helper reads a changed file through an
unresolved computed path and you want to select only those test files rather
than a whole runner project or the full suite. It works with or without named
runner projects and may be combined with `targets`. Each positive `tests`
pattern and the ordered `tests` list as a whole must match at least one
discovered test for that runner; planning fails with the config file, field,
and pattern when none match (and does not report that error while planning a
different runner). A change-category `fallback` naming the trigger selects both
its `targets` and `tests`.

`vitest-ci-path-coverage` `projectFilters` keys off runner-project `targets`
when a trigger has them, and off the trigger `name` only when `targets` is
empty. Do not list both the alias and the runner project for the same paths.

The object form `fullSuiteTriggers.projects.<name>` still works. Treat it as
deprecated for dummy `root: .` buckets. Its path patterns are resolved relative
to the referenced project's `root`; named `fullSuiteTriggers` list entries
remain repository-relative.

A boolean or path-list entry whose name has no matching top-level `projects:`
key loads, has no effect on test plans, and prints a deprecation warning. This
is the behavior of v0.109.124. Move its paths to a named
`fullSuiteTriggers` list entry to make them apply. A target-scoped entry
(`paths` and `targets`) with no matching top-level project is a configuration
error.

Named triggers with non-empty `targets` or `tests` are structured triggers. When a
matching changed file is itself a discovered test, the planner runs that test
and its normal graph dependents without expanding the trigger targets or tests. Opt in
only the trigger that intentionally represents a changed-test policy suite:

```yaml
testPlan:
  vitest:
    fullSuiteTriggers:
      - name: import-boundary-policy
        paths: [src/**/*.test.ts]
        targets: [policy]
        includeChangedTests: true
```

Named triggers can also specify opt-in `taskInputs` (with or without `paths`)
to map Turborepo (`turbo.json`) or Nx (`nx.json`, `project.json`) task inputs
to explicit runner `targets`:

```yaml
testPlan:
  vitest:
    fullSuiteTriggers:
      - name: web-turbo-test
        taskInputs:
          - turbo:
              config: turbo.json
              task: test
              package: web
              projectRoot: apps/web
        targets: [web]
      - name: api-nx-test
        taskInputs:
          - nx:
              config: nx.json
              project: apps/api/project.json
              target: test
        targets: [api]
```

Globs match as each tool matches them; see
[How task input globs match](checks.md#how-task-input-globs-match).

`taskInputs` never follows the dependencies Nx infers from source imports. A
trigger has no `entrypoints`, so when the warning about them appears, add the
imported source files to the trigger's `paths`, or declare the dependencies in
`implicitDependencies` or `package.json`.

When `taskInputs` is omitted, no Turbo or Nx files are read. Missing or
malformed config files, missing tasks/targets, cyclic `namedInputs`, and
unsupported input entries emit `task-input-unanalyzable` warnings in the plan
report instead of being skipped silently.

## Project-keyed triggers (deprecated)

`fullSuiteTriggers.projects` accepts legacy broad triggers and target-scoped
triggers. A negated path must include a pattern after `!`. A target-scoped
trigger selects only tests owned by the named runner projects:

```yaml
projects:
  database-resources:
    root: .
testPlan:
  vitest:
    fullSuiteTriggers:
      projects:
        database-resources:
          paths:
            - migrations/**/*.sql
            - "!migrations/archive/**"
          targets:
            - database
```

`targets` are Vitest or Playwright runner project names, not top-level
`.no-mistakes.yml` project names. Every target must resolve to exactly one
discovered project for the selected framework. Unknown and ambiguous names are
configuration errors and include the config path in the diagnostic. Target
names use exact matching and each `targets` list must not repeat an exact name.
A matched target-scoped trigger reports reason `configured-trigger` and does not set
`fallback_triggered`. Environment include/exclude filters and limits are
applied after target expansion.

Target-scoped triggers do not expand from a matching discovered changed test
by default. The changed test and tests that depend on it remain eligible through
the ordinary graph plan. Set `includeChangedTests: true` on an individual
structured trigger to allow its configured runner targets to expand from such
a change. That per-trigger opt-in overrides framework-level
`ignoreChangedTests` for the structured trigger. Legacy boolean, path-list, and
named triggers without targets keep their existing `ignoreChangedTests` and
full-suite fallback behavior.

Legacy boolean and path-list forms remain broad full-suite fallbacks:

```yaml
testPlan:
  vitest:
    fullSuiteTriggers:
      projects:
        shared: true
        generated:
          - generated/**
          - "!generated/fixtures/**"
```

Legacy path lists and target-scoped `paths` use ordered gitignore-style
matching: a later `!` pattern excludes an earlier match, and a still-later
positive pattern can include it again.

Changes to the root `.no-mistakes` config or files under `.no-mistakes/`
invalidate only frameworks whose effective `testPlan` or `tests` configuration
changed. Formatting-only edits do not trigger a suite. Revision and inline-diff
inputs compare the old and new semantic configuration, including fragments,
when both versions can be read; changed-file-only inputs and unreadable or
malformed historical versions fail open to the normal global-config fallback
behavior.

Dotnet and Swift plans use explicit config for source-graph targeting. When
`tests plan dotnet` or `tests plan swift` can discover native tests but cannot
trace the native source/project change, the plan falls back to framework-scoped
discovered tests and reports `fallback_triggered`/`fallback_reason`.

## Dotnet

Dotnet test plans are configured under `tests.dotnet` and `testPlan.dotnet`.
Projects are explicit; no `.csproj`, `.sln`, or `.slnx` is scanned unless it is configured.
That explicit project or solution map is what `tests plan dotnet` uses for
source-graph targeting. Without a project `include`, every compile member
of a test project is eligible, subject to its configured exclusions.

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
testPlan:
  dotnet:
    environments:
      pre-push:
        groups:
          - type: direct
          - type: dependencies
```

Dependency groups use the canonical graph, including C# namespace imports, type
references, and `.csproj` `ProjectReference` edges. The `coverage` group is
Playwright-only; Dotnet plans reject it with a framework-specific error.
Dependency-only `.csproj`, nearest-ancestor `Directory.Packages.props` (plus
an explicitly imported ancestor central manifest), and
per-project `packages.lock.json` changes, including TFM/RID variants such as
`packages.net10.0-maccatalyst.arm64.lock.json`, seed the exact consuming project and
its downstream tests. Configured test projects are discovered independently of
solution membership, so their execution target remains the test `.csproj`.
Literal imports and the standard parent-search `GetPathOfFileAbove` import are
recognized; conditional imports are included conservatively, while XML comments
and CDATA are ignored. An unterminated ignored region conservatively retains
all ancestor central manifests rather than silently omitting their consumers.
`Directory.Build.props`, `Directory.Build.targets`, `NuGet.config`, and
`global.json` retain broad native fallback behavior.
If the configured project graph cannot trace a native source/project change but
native tests are discoverable, the plan falls back to the framework-scoped
discovered tests and sets `fallback_triggered`/`fallback_reason`.

## Swift

Swift test plans are configured under `testPlan.swift` and support `direct`,
`dependencies`, and `sample` groups. The `coverage` group is Playwright-only;
Swift plans reject it with a framework-specific error.
`tests.swift.packages` provides the explicit package roots used for
source-graph targeting. Test target paths declared in the package manifest
include support files alongside runnable tests. Literal `sources` and
`exclude` arrays narrow the target’s source membership.

```yaml
test_plan:
  swift:
    fullSuiteTriggers:
      - name: swift-clients
        paths:
          - core/Package.swift
          - ui/Package.swift
    environments:
      pre-push:
        groups:
          - type: direct
          - type: dependencies
```

Dependency groups use the canonical graph, including Swift imports, Swift symbol
references, SwiftPM target dependencies, and HTTP edges from Swift endpoint
literals to configured backend routes.
Use `--include-glob` / Node `includeGlob` to plan one package or project slice.
Configured Swift plans apply the filter before limits and fallback selection, so
group counts and execution targets describe only the selected slice.
Static dependency-only `Package.swift` changes and `Package.resolved` pin
changes seed the owning package. Local package dependencies propagate that
impact to downstream configured packages; target names are resolved within
their owning package rather than globally.

In `Package.swift`, a changed name, path, URL, registry ID or version in
`.package(...)` or in a target's `dependencies` or `plugins` list is static
when the whole value is literal. Escapes in strings and literal arrays in
`Version(...)` are allowed. A variable, `"Core\(edition)"`,
`"Core" + edition` or `.branch(name)` there gives the
`swift-manifest-unsupported-dynamic` warning. The plan then keeps the tests of
the package and of the packages that depend on it. It selects the full suite
only when a `fullSuiteTriggers` pattern matches the manifest or
`globalConfigFallback` is on. A target's own name, or a list given as a
variable (`dependencies: shared`), is not checked and does not give that
warning. To fix the warning, write the values as string literals.

If the configured package graph cannot trace a native source/project change but
native tests are discoverable, the plan falls back to the framework-scoped
discovered tests and sets `fallback_triggered`/`fallback_reason`.

Semantic reports can replace configured broad path triggers through
[`changes.categories` and `supersededByChanges`](changes.md). Without a report,
existing trigger and lockfile routing behavior is unchanged.

### JSON assets

When a loader exposes aliases, use an ordered `keyJoin` to translate changed
IDs into the literal keys passed to the accessor. For example, a change to
ID `a` matches both rows in
`[{"copyId":"a","alias":"sky"},{"copyId":"a","alias":"blue"}]`.
The planner follows `t("sky")` and `t("blue")`.
For an array such as `{"a":[{"id":"ok","label":"Sky"}]}`, an edit to
`label` matches the array path `a`, the record ID `ok` and its full path
`a.ok`. A reader can look up the array by `a` and then read its first
record. Dropping that path when `ok` has a row would miss that reader.
For `{"messages":{"a":{"choices":[{"id":"1","label":"Sky"}]}}}`,
editing the label also follows aliases for the enclosing object ID `a`.

In `{"messages":[{"id":"a"},{"id":"messages"}]}`, editing `a` skips
aliases reached only through the container or qualified path when every
reader uses a strict record lookup such as
`translations.messages.find(row => row.id === copy?.id)` and the planner
can trace the configured joins back to the accessor argument. If a reader
also uses the array itself or the lookup is ambiguous, both paths remain
eligible. Editing the record named `messages` still follows its own aliases.

```yaml
testPlan:
  jsonAssets:
    catalog/translations/*.json:
      recordKey: id
      accessors: [t]
      keyJoin:
        - file: catalog/aliases.json
          recordKey: copyId
          select: alias
```

The source path accepts repository-relative globs. Each step reads one
repository-relative JSON array and matches its string `recordKey` field
against the previous keys. All matching `select` strings feed the next
step. An empty match contributes no keys. Editing a step file starts with
the old and new selected values of changed rows and runs the remaining
steps. Missing files, invalid arrays or missing string fields keep whole-file
selection and produce a `json-asset-key-fallback` warning naming the step.

For an object such as `{"messages":{"a.b":{"value":"Sky"}}}`, an edit to
`value` can reach a join row keyed by `a.b`. Keeping the original property
name avoids confusing a literal dot with a nesting boundary. If several interior levels could
contain the ID or multiple keys match a wrapped object edit, the planner cannot tell
which key identifies the record. It keeps whole-file selection and emits
a `json-asset-key-fallback` warning. An unmapped array record still
contributes no aliases.

An escaped module namespace matters only when a reader is visible or
cannot be ruled out. A plain `export *` omits the default and yields to
explicit exports. An `export * as dictionary` exposes the nested namespace.
Erased TypeScript declarations cannot hide runtime readers. A star from
an external `node:` builtin or repeated aliases of a known non-reader can
still allow narrowing. Unresolved cycles and bare names that may be runtime
aliases keep whole-file selection. A parameter called `require` can receive
a loader even when callers pass `String`, because the runtime can replace
that global. A quoted path and a template literal without substitutions
identify the same module even without another import. Both ordinary and
key-filtered plans follow the injected dependency. An inline loader
passed to an imported helper resolves paths from the caller. Named
and namespace callbacks retain their defining module across re-exports. A CommonJS callback resolves relative
paths beside its defining file, including through literal `require`
forwarders. The last assignment to the requested export determines its
origin. Writes through `exports` count when they reach the final exported
object. If the
loaded module can expose a reader, the planner keeps whole-file selection
even when the caller intended to pass a formatter.
A loader may use a different spelling from an import of that module.
If the graph cannot resolve a static loader path, or a dynamic `import()`,
`require`, or `createRequire` path is computed or its loader escapes
through an alias, the planner keeps whole-file selection for catalogs on
which the file depends. Direct `.resolve(...)` calls on `require` or `createRequire(...)` loaders
keep narrowing when the argument resolves to a non-catalog module or builtin,
while resolving the affected catalog or a non-static path retains whole-file
selection. Metadata comparisons, unary checks, and safe property reads
(`.filename`, `.id`, `.path`, `.loaded`) on `require.main` or `createRequire(...).main`
do not mark the loader as escaped, whereas passing `require.main` as a value,
calling `.call`/`.apply`/`.bind`, calling `require.main.require(...)`, or
reading unknown computed keys on `module` or loader objects retains whole-file
selection.

Symbol-level planning checks the exported binding against the specific
catalog it reads. A matching name alone cannot establish ownership.
Re-exporting the raw catalog, using a dynamic key, passing a reader as
a value or reading the catalog outside a proven accessor keeps the
ordinary test set.

An opt-in `testPlan.jsonAssets` policy identifies JSON files whose consumers
look up individual keys. Vitest, Playwright, Jest, and combined test plans use
the change diff to follow those lookups into affected tests. A translation
catalog edit can select the test for the screen that displays the edited
string while leaving other screens outside the plan. Key evidence follows
accessor bindings. If lookup requires a scoped translator or another
untraceable operation, the planner keeps the ordinary whole-file selection.
The policy can only narrow the ordinary plan. See the bundled
[test planning reference](../../tests.md#json-asset-keys)
for the policy and fallback behavior.
