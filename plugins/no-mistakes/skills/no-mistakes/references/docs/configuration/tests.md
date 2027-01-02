<!-- cspell:ignore autolib autobins autotests -->

# Tests And Selectors

`tests` config describes runner configs, project policies, and Playwright
selector extraction.

Test and runner mappings reject unknown keys when any command loads the
configuration. The loader also validates fixture registry and always-include
globs, `tests.playwright.testInclude` and `tests.playwright.testExclude`, and
the `include` and `exclude` globs of runner projects. Playwright route coverage
sources require nonempty `include`, `routes`, and `helpers` lists and valid
include globs, including sources declared per app.

For a “matches no visible files” warning, check the indexed project `include`,
`tests.playwright.testInclude`, `tests.impact.alwaysIncludeTests`, or
`changes.categories.<name>.tests` entry against visible repository paths.
Correct stale entries or leave intentional future paths in place. A complete
check evaluates positive patterns before exclusions and test filters.
For a rule warning that a Bun or Vitest project matches no files, compare
its `include` with `exclude`. Narrow the exclusion if it covers every match.
Remove leading `!` entries from `tests.impact.alwaysIncludeTests`,
`changes.categories.*.tests` and `tests.playwright.testInclude` unless
the path literally starts with `!`. Use `tests.playwright.testExclude` to
exclude Playwright tests.

For nested Vitest tests use `src/**/*.test.ts`. A single `*` stays in one
directory in test planning even when a rule accepts nested files. If the
pattern could not be read, check for unclosed groups.

In runner projects and `checks.commands`, move `!**/*.spec.ts` from
`include` to `exclude` as `**/*.spec.ts` to exclude specs. Test discovery
reads the leading `!` literally. Vitest CI path coverage treats it as
subtraction and also honors runner excludes. Runner warnings leave
`!(...)` alone.

For top-level `projects`, check `testPlan.*.fullSuiteTriggers.projects`
first. A `true` entry inherits the project's ordered includes. Keep the
leading `!` there to subtract files from triggers and Vitest CI path
coverage. Moving it to `exclude` would lose that subtraction. Rule scoping
reads `!` literally, so add a separate exclude for rules if needed.

Use `src/**` or `**/dist/**` to exclude a subtree. In project rule scopes
and check commands, `src/*.ts` includes nested files too. Commands drop
trailing slashes, so `dist/**/`, `src/*`, `**` and `{dist/**,build/**}`
still exclude descendants while `**/dist/`, `packages/*/dist/` and
`{dist,build}/` miss files below the directory. For brace lists with a
dead branch such as `{dist/**,build}/` or `{dist/**,build/}`, end each
directory branch with `/**`. Project rule scopes keep the trailing slash.

A leading `./` is ignored, so `./tests/**` matches the same files as `tests/**`,
in the globs of runner projects and `configs`, `testPlan` environments,
`tests.impact.alwaysIncludeTests`, `tests.impact.registries`, route coverage
sources, and the Playwright `testInclude`, `testExclude`, `selectorInclude` and
`selectorExclude` lists. The same holds for `include` and `exclude` globs read
from runner config files: a `vitest.config.ts` with
`include: ["./src/**/*.test.ts"]` selects the tests under `src/`. A Playwright
config's `testIgnore` is the exception: Playwright matches it as written, so
`./slow.spec.ts` there ignores nothing. Write `slow.spec.ts`.

For opt-in canonical route credit from registered Vitest integration tests, see
[integration route coverage](integration-route-coverage.md).

```yaml
tests:
  playwright:
    configs: tests/playwright.config.ts
    testIdAttribute: data-pw
    selectors:
      testIds: [data-testid, data-pw]
      htmlIds: true
      componentTestIds:
        testId: data-testid
    selectorRoots: ["web"]
    selectorInclude: ["web/components/**/*.tsx"]
    selectorExclude: ["web/generated/**"]
  vitest:
    configs: vitest.config.mts
  jest:
    configs: jest.config.js
  swift:
    packages:
      - swift-clients/core
      - swift-clients/ui
    projects:
      swift-core:
        include:
          - swift-clients/core/Tests/**/*.swift
  rust:
    packages:
      - crates/tool
```

Selector settings feed Playwright coverage, route impact, and graph edges.

`selectorRoots` picks the directories that are walked for selector sources.
`selectorInclude` and `selectorExclude` then filter the source files found
under those roots; both are globs matched against the path relative to the analysis root (`--root`), not to each `selectorRoots` entry: with `selectorRoots: ["web"]` write `web/components/**`.
`selectorInclude` defaults to empty, which keeps every source file under the
roots; when set, a file must match at least one pattern. `selectorExclude`
removes files and wins over `selectorInclude`. Playwright coverage and route
analysis also add default `*.test.*` and `*.spec.*` exclusions to it, which stay
in effect when you add your own patterns. `data-pw` does not add them; it
filters test files only by `testExclude`. `selectorInclude` never widens the search: a file outside
`selectorRoots` is not read even if it matches. Add a new directory to
`selectorRoots` first, then adjust `selectorInclude` if it would otherwise
filter the new files out.

`tests.playwright.coverage.routes` and `tests.playwright.coverage.selectors`
default to `true`. Set `routes: false` to skip uncovered-route *findings*
while keeping `[route]` graph edges used by `tests plan`. `ignoreRoutes`
remains for specific path exceptions. Test-file globs
(`**/*.{test,spec}.{ts,tsx}`) are excluded from selector *declaration* scans
by default; they still count as coverage evidence.

Language frontends are explicit. Empty lists disable analysis. The [test correspondence profiles](../../rules/test-correspondence.md#layouts) use these roots for ownership and resolved subject checks.

```yaml
tests:
  python:
    packages: [backend]
  go:
    modules: [services/worker]
  rust:
    packages: [crates/api]
  rails:
    apps: [apps/web]
  php:
    framework: laravel
    apps: [services/api]
  java:
    packages: [services/api]
  kotlin:
    packages: [services/api]
  elixir:
    apps: [apps/web]
  dart:
    packages: [apps/mobile]
```

When `tests.playwright.configs` and `--playwright-config` are both omitted,
`no-mistakes` automatically discovers Git-visible `playwright*.config.*` files
directly under `--root`. Outside a Git checkout, `.gitignore` and `.ignore`
files are still applied. Explicit config paths remain authoritative and may
refer to ignored files.

For a package-local Vitest run, key `workingDirectories` by an explicit path
in `configs`. A leading `./` is optional. Literal braces are valid in paths such
as `"{app}/vite.config.ts"`. Replace a glob with individual config
paths before mapping their directories. Omit entries that run at the repository root.

```yaml
tests:
  vitest:
    configs: [vitest.config.ts, pkg/vite.config.ts]
    workingDirectories:
      pkg/vite.config.ts: pkg
```

Choose an existing root-relative folder inside the repository. For a mapped
config, write a relative `test.root` from that folder. Without a root, the
folder itself is the project root. Keep absolute roots unchanged. Resolve
include and exclude patterns, additional suites, `setupFiles` and `globalSetup`
from the project root. Resolve string projects such as `"./sub"`, folder globs
and their exclusions from that same root, including in JSON workspaces on
Vitest versions that support `--workspace`. A config found through a string
entry resolves its own settings from its folder.

For a missing or escaping folder, correct the path or remove the mapping. Run each printed
subshell from the root. In Node resolve `target.cwd ?? "."` or `check.cwd ?? "."` against the root
and pass it as the spawn working directory. Use the returned arguments as-is.

`tests.vitest.configs` explicitly accepts `vitest.workspace.*` and
`vitest.projects.*` for the extensions `ts`, `mts`, `cts`, `js`, `mjs`, `cjs`,
and `json`. When omitted, default discovery includes Git-visible root
`vitest.config.*`, `vitest.workspace.*`, and `vitest.projects.*` files,
including JSON project arrays. Project-array sources export project arrays
directly; JSON arrays support static inline project objects and string project
paths/globs and are parsed as JSON, not JavaScript. When a root
`vitest.workspace.*` or `vitest.projects.*` source exists, it takes precedence
over sibling default `vitest.config.*` files; list a root config in that array
when it must also run as a project. Explicit `tests.vitest.configs` remains
authoritative.

Dotnet, Swift, and Rust/Cargo test plans use explicit config for source-graph
targeting. `tests.dotnet.projects` or `tests.dotnet.solutions`,
`tests.swift.packages`, and `tests.rust.packages` are the explicit inputs;
`no-mistakes` does not infer repository-wide project or package scans. When
`tests plan dotnet`, `tests plan swift`, or `tests plan cargo` can discover
native tests but cannot trace the native source/project change, the plan falls
back to framework-scoped discovered tests and sets
`fallback_triggered`/`fallback_reason`. Cargo has no import graph, so a changed
`.rs` file outside `tests/` (or a `Cargo.toml`) in a configured package selects
that package's discovered tests.

Language test plans follow the same native shape. Configure
`tests.python.packages`, `tests.go.modules`, `tests.rust.packages`,
`tests.rails.apps`, `tests.php.apps`, `tests.java.packages`, `tests.kotlin.packages`, `tests.elixir.apps`, or `tests.dart.packages`. Empty lists disable that frontend.
`tests plan python|go|cargo|rails|php|java|kotlin|elixir|dart` then emits `pytest` /
`python -m unittest`, `go [-C <module>] test`, `cargo test -p`, `bin/rails test` / `rspec` / `ruby -I<dir>lib -I<dir>test -e 'ARGV.shift(ARGV.length).each { |path| require File.expand_path(path) }' --`,
`phpunit` / `php artisan test`, `mvn test [-f <package>/pom.xml] -Dtest=`,
`gradle [-p <package>] test --tests`, `mix test <path>`, or `dart test <path>` targets. Nested Elixir apps and Dart packages carry the app or package root as target `cwd`, and paths are relative to it. Untraceable source under those
roots falls back to discovered tests in the owning package, module, or app.
For `tests.rails.apps`, a directory containing `bin/rails`, `config/application.rb`, or
`config/routes.rb` (or a subdirectory inside one) is treated as a Rails app: it uses
suffix-only discovery (`*_spec.rb` under `spec/`, `*_test.rb` under `test/`) and runs
Minitest files with `bin/rails test`. Without those markers, it is a standalone Minitest
suite: discovery also matches `test/**/test_*.rb` (excluding `test_helper.rb`) and runs
Minitest files with `ruby -I<dir>lib -I<dir>test -e 'ARGV.shift(ARGV.length).each { |path| require File.expand_path(path) }' --`
so batched files all execute; `*_spec.rb` files stay on `rspec`.
Each `tests.python.packages` entry also sets where absolute imports resolve; see
[Python import roots](../../tests.md#python-import-roots).

## Python runner

Set [`tests.python.runner`](../../tests.md#python-runner) to `pytest` for file
selection with pytest, `unittest` for standard library tests, or `django` to
initialize Django before running tests. For `django`, set
`tests.python.settingsModule` to the dotted settings module. All listed packages
use the same choice. Run each group from its `cwd` with the shared options
followed by the paths or Django module labels in `testFiles`.

With no runner, `tests.py` uses unittest and other files use pytest from the
repository root. A test importing `django.test` warns under inferred unittest
even if pytest has Django settings.

## Unsupported Vitest keys

Configuration loading rejects these keys. Use the supported fields below.

| Unsupported key | Supported configuration |
| --- | --- |
| `tests.vitest.config` | Put the path or list of paths in `tests.vitest.configs`. |
| `tests.vitest.suites` | Put each suite under `tests.vitest.projects.<name>` and use the suite name as the mapping key. |
| `tests.vitest.projects.<name>.integrationSuites` | Use the field name `integration_suites` on that project. |

## Explicit Vitest projects

`tests.vitest.projects` can declare project ownership directly when a Vitest
config is too dynamic to parse statically:

```yaml
tests:
  vitest:
    configs: vitest.config.mts
    projects:
      backend:
        include: [backend/**/*.test.ts]
      web:
        include: [web/**/*.test.ts]
        exclude: [web/**/*.generated.test.ts]
        setup_files: [web/test-helpers/vitest.setup.web.mts]
```

These policies are also used by `vitest-project-mapping` when that rule sets
`explicitProjectsOnly: true`, and by [`forbidden-calls`](../../rules/forbidden-calls.md)
Vitest and Playwright roots (`vitest: true`, `playwright: true`, and named
project lists).

`setup_files` declares setup modules for this named Vitest project's matched
tests. Paths are relative to the repository root, even when Vitest project
definitions live in imported modules. `test-no-unmocked-dynamic-imports`
recognizes mock registrations in these modules and their statically imported
helpers. It combines them with setup files recovered from readable Vitest
configs, then applies each project's include and exclude matchers independently.
The rule processes setup files in their declared order, so a mock in a later
setup cannot suppress an earlier setup's imported helper.
If a test belongs to multiple selected named projects, the rule checks its
dynamic imports in each project context. A mock from one project's setup does
not cover another project's execution. Each matching runner config is checked
in its own context, so one config's setup mocks cannot cover another config's
execution. Jest setups remain separate from Vitest project contexts.
An explicit setup path must exist in the analysis file inventory, and a
project with `setup_files` must have a nonempty `include` matcher; invalid or
missing paths report a configuration warning and skip the rule in aggregate
checks rather than silently dropping the setup mock.

## Playwright file matchers

When `projects` is absent, the root `testDir` determines where to look for tests.
An effective `testDir` method or accessor makes the directory unknown. Runner
discovery rejects it at the root or on a project because falling back to the
parent directory could assign unrelated tests to that project. A later literal
on the same object replaces the accessor. A project with its own literal
directory also bypasses a root accessor. A missing or empty project list
uses the root directory.
Static object spreads take effect in source order. A directory supplied
by a later spread replaces an earlier directory on the same project.
A project with `testDir: getDirectory()` cannot fall back to the root.
An opaque spread after a dynamic root or project directory leaves the error
in place. Set a literal `testDir` after the spread to restore discovery.

A variable such as `projects: projectList` can point elsewhere. The check reports
incomplete project selection because scanning only the root could miss those tests.
Flow checks still run for known projects and explicit `testInclude` paths.
Selecting a named config keeps unrelated project-list errors out of its report.
Graph preparation uses the runner’s project-list resolver for variable-backed
and imported arrays. This preserves route and selector dependencies even if the
spec never imports the changed frontend file. Test planning resolves aliases in
the importing package and carries each project's `use.baseURL` and
`use.testIdAttribute` into route and selector matching. For compatibility, graph discovery also
recognizes literal `baseURL` and `testIdAttribute` fields directly on a project.
Nested `use` values take precedence. An explicitly `undefined` setting resets to
the root value, even when it masks a direct literal. An omitted setting leaves
the direct literal in effect.
A Playwright device descriptor holds neither setting, so
`use: { ...devices["Desktop Chrome"] }` and `use: devices["Desktop Chrome"]` keep
both root values. `devices` must come from a Playwright package.
A spread only hides a setting when it can hold that setting's key. A
conditional or static object spread whose keys are all foreign, such as
`...(process.env.CI ? { launchOptions: { slowMo: 50 } } : {})`, keeps the root
value, however opaque its values are: a value cannot add a key. The condition
of such a spread must be a plain read: `||`, `??` and a computed read such as
`process.env["CI"]` leave the setting unknown. So do a conditional branch that
holds the key itself, a condition that is a call such as `isCI()`, a computed
key, a call such as `...getOptions()`, and an imported object spread inside
`use`. When such a spread can supply `baseURL`, an absolute URL that the config
file writes for it stays an origin of the app, so a spec that opens it gets a
warning when it loses its match. The URL can be in the spread itself, in the
arguments of its call, or behind a top-level `const`. An imported object and
the body of a `function` declaration are not read: a spec can lose its match to
a URL there without a warning. Test plans and `playwright check` warn
about an unknown setting only when it costs a match; see
[`playwright check`](../cli/playwright-check.md).

An opaque `use` factory can replace either setting, so graph discovery cannot
assume the root URL or test ID attribute still applies. If no project can be
evaluated, graph discovery uses the runner's root scope so direct imports still
count. Standalone Playwright commands still reject unresolved lists. Root
object spreads follow property order. A known object without `projects`
preserves the previous list, while a later list replaces it.

Static `testMatch` and `testIgnore` accept string globs, RegExp literals, and
arrays mixing both at the config root or within `projects`. Regexes match the
absolute file path within the project's `testDir`; strings keep their existing
config-relative glob behavior. An explicit empty `testMatch: []` selects no
files. Project `testMatch` overrides the root matcher, while root and project
`testIgnore` exclusions are combined.

The static regex subset supports ordinary path patterns and the `i`, `m`, `s`,
`g`, `y`, `d`, and `u` flags where their semantics can be preserved. Non-Unicode
wildcards are limited to ungrouped `.*` and `.+` runs; non-Unicode negated
classes, non-ASCII pattern literals, and multiline anchors are uncertain. Each
file starts with a fresh match: global regexes
have no retained position, and sticky regexes start at offset zero. Constructs
with incompatible engine semantics (including Unicode character-class escapes,
identity escapes, lookaround, backreferences, and `v` mode), dynamic values, and
invalid globs produce scoped uncertainty instead of aborting aggregate `check`.
Its JSON `warnings` name the config file and property line. Unknown includes
retain candidates only within that project's `testDir`; unknown excludes cannot
remove candidates. Supported array entries and other projects still run. Treat
coverage as uncertain until the matcher is rewritten using supported literals.
A matching supported entry in a mixed include array proves inclusion for
that file. Known exclusions still remove files, and an unresolved exclusion
keeps the remaining matches provisional.
Runner-only forbidden-call roots retain the same warnings and skip uncertain
projects instead of reporting calls from files that may not be tests.
Integration-suite checks skip projects with uncertain matchers and report their
config/property diagnostics; known suites and other check domains continue. A known
sibling project or an explicit project `include` override keeps its own scope.

Standalone `playwright check --json` and `playwrightCheck()` include a `warnings`
array when matcher selection is uncertain; complete selections omit that field.
The text report displays those warnings instead of claiming full coverage, and
the standalone CLI exits 1 when warnings remain.

## Jest

`tests.jest.configs` lists explicit Jest config files (including `package.json`
with a `"jest"` object) for `tests plan jest`. Empty lists disable discovery;
`no-mistakes` does not scan for `jest.config.*` at the repo root. Static
`projects`, `rootDir`, `roots`, `testMatch`, `testRegex`, and full-path regex
`testPathIgnorePatterns` determine per-project test ownership; `setupFiles`,
`setupFilesAfterEnv`, `globalSetup`, `globalTeardown`, `moduleNameMapper`, and
`testTimeout` are scoped to each project. When neither `testMatch` nor
`testRegex` is present, the shared Vitest/Jest test globs apply within each
project's `roots`. Dynamic or unresolved Jest setup declarations emit warnings
and trigger conservative project-bounded fallback. Jest does not copy Vitest
`setupFiles` / `globalSetup` edges.

`rootDir` is read as a string, `__dirname`, `import.meta.dirname`, the usual ESM
definitions of `__dirname`, and `path.join` or `path.resolve` of that folder and
strings. In a spread base config that folder is the base file's own. A matcher or setup file that is assigned to the exported config
(`config.testMatch = [...]`) is added to those in its object. One that may not run,
such as in an `if`, selects every file in `roots` and warns. An assigned `rootDir`,
`roots`, `projects` or `testPathIgnorePatterns` is not read: write it in the object.
When a call merges several objects, only the first one is read.

`projects` entries are read as Jest reads them:

- In an inline project's `rootDir`, a leading `<rootDir>` is the folder of the
  config file that lists the project. So is a missing `rootDir`.
- Jest reads a plain relative inline `rootDir`, such as `'packages/a'`, from the
  folder it is started in. A plan cannot know that folder, so it takes the first
  of these under which the folder exists: the parent's `rootDir`, the config
  file's folder, the plan root. Write `'<rootDir>/…'` for one meaning
  everywhere.
- An inline `rootDir` that names no folder with a file in the plan, relative or
  `<rootDir>/…`, warns with the value, because that project has no tests. Correct
  the path. A file path names no folder, and a folder outside `--root` holds no
  such file, so both warn too.
- A config listed as a project is one project: its own `projects` are ignored,
  and the plan warns, unless they name only that config. Add the config to
  `tests.jest.configs` to plan its `projects`; that also clears the warning.
- In a longer list, `'<rootDir>'` or `'.'` adds the folder's default config, or
  else its `package.json`. That is the listing config only when the listing
  config is that file; it is then added once.
- When `projects` has exactly one entry and it is the config's own `rootDir`
  folder, written with `<rootDir>` or as an absolute path, the project is the
  listing config itself, as for `jest --config`. `'.'` is not: Jest reads that
  folder's default config for it, so write `'<rootDir>'`.
- When that folder is not the plan root, the folder's default config is planned
  as well, if there is one. Jest uses the listing config only when it is started
  in that folder, and started elsewhere it looks for the folder's default config
  instead. A plan cannot know which.
- There the printed `--config` of the listing config does not run its tests,
  unless it is the folder's default config itself, and no command from the plan
  root does. The plan keeps the selection and warns. Remove `projects` from that
  config: a list that names only its own folder adds nothing.
- A listed config with its own `projects` runs through the listing config with
  `--selectProjects`, because `--config` on it would run its `projects`. Give it
  a `displayName` so the command can select it.
- A folder entry uses its `jest.config.*`, or else its `package.json`. A
  `package.json` whose `jest` key is absent or `null` gives a project with
  default options and that folder as `rootDir`.

An entry that cannot be resolved, or a `package.json` that it needs and that
cannot be read or parsed, warns `Cannot resolve all Jest projects or matchers`.
A glob that names files, such as `'<rootDir>/packages/*/package.json'`, skips
such a file without a warning while another file matches. The other projects are
still planned.

```yaml
tests:
  jest:
    configs: jest.config.js
    projects:
      unit:
        include: [src/**/*.test.ts]
```

Recovered Vitest/Playwright/Jest config projects and explicit project policies are
authoritative test universes. Generic filename fallback is used only when that
runner has no recovered projects; it does not add tests outside configured
`include`/`exclude` globs. Vitest and Playwright also reserve each other's owned
files before applying that fallback, while an explicit overlapping policy for
the requested runner remains authoritative. Jest never uses filename fallback.
Dotnet and Swift keep their documented explicit native full-suite fallback
behavior.

## Dotnet

`tests.dotnet.projects` lists explicit .NET project mappings used by
`tests plan dotnet` for source-graph targeting. `tests.dotnet.solutions` can
add the projects listed in a solution (`.sln` or `.slnx`), but `no-mistakes`
does not infer repository-wide `.csproj`, `.sln`, or `.slnx` scans.

Use `tests.dotnet.projects` when a project needs named include/exclude policies
or a stable mapping from source changes to test projects. When native tests are
discoverable but the source/project change cannot be traced, `tests plan dotnet`
falls back to framework-scoped discovered tests and sets
`fallback_triggered`/`fallback_reason`.

## Multiple configs

`configs` accepts a single path or a list. When several configs are listed,
`tests plan` builds runner targets per config:

```yaml
tests:
  playwright:
    configs:
      - playwright.config.mts
      - playwright.credentialed.config.mts
```

Ownership is **config-scoped by `testDir`**. When two configs' `testDir`s
overlap — for example a broad `./playwright` and a nested
`./playwright/credentialed` that share a project name like `chromium` — a spec is
attributed to the config with the deepest (most specific) `testDir`. The spec
gets a single target carrying that config's `--config` path, instead of a
duplicate target for the broader config. Configs with sibling or identical
`testDir`s, and explicit `projects` policies, still emit a target each.

## Multiple frontend apps

`playwright-coverage` and `playwright-unique-test-ids` resolve a Playwright
project's route root (`frontendRoot`, defaulting to `<root>/src/app` then
`<root>/app`, whichever exists) and selector root (`selectorRoots`,
defaulting to the whole app package, not just the route directory — so
sibling directories like `src/components` keep selector coverage) from the
repository's `type: nextjs` projects.

With exactly one `type: nextjs` project configured (or none, with a unique
`next.config.*` discoverable at the repository root), this happens
automatically. With more than one `type: nextjs` project, each Playwright
project needs an explicit binding to a specific app; leaving one unbound is a
configuration error rather than a fallback to whichever project happened to
sort first.

When there is no `type: nextjs` project *and* no discoverable `next.config.*`
at all — no frontend-app signal whatsoever — no app can be resolved, so none
of the above applies. `frontendRoot` falls back to the bare `app` literal (or
`<root>/app` when it exists), and `selectorRoots` falls back to matching
`frontendRoot` exactly rather than the whole package — the same defaults
`no-mistakes` used before per-app resolution existed. Configure a
`type: nextjs` project (with an explicit `root:` if it can't be inferred) to
get the wider, decoupled default described above.

Bind via the rule's own `projects:` list — the default mechanism:

```yaml
projects:
  control-web:
    type: nextjs
    root: services/web
  agent-web:
    type: nextjs
    root: services/agent-web

rules:
  - rule: playwright-coverage
    projects: [control-web]
    tests:
      playwright: [control]
  - rule: playwright-coverage
    projects: [agent-web]
    tests:
      playwright: [agent]
```

Or bind per Playwright project directly under `tests.playwright.apps`. A
single unbound rule (`- rule: playwright-coverage` with no
`tests.playwright` list) then applies once per `apps` entry:

```yaml
tests:
  playwright:
    apps:
      control:
        project: control-web
      agent:
        project: agent-web
rules:
  - rule: playwright-coverage
```

Each entry under `tests.playwright.apps.<name>` accepts:

| Field | Meaning |
| --- | --- |
| `project` | The `.no-mistakes.yml` `projects:` key this Playwright project exercises. |
| `frontendRoot` | Overrides the resolved app's route root for this Playwright project only. Does not change the shared frontend-app resolution used by graph/check. |
| `selectorRoots` | Overrides the resolved app's selector roots for this Playwright project only. |
| `rewrites` | Overrides the resolved app's rewrites for this Playwright project only. |
| `ignoreRoutes` | Overrides `tests.playwright.ignoreRoutes` for this Playwright project only. |

An `apps` entry that sets `frontendRoot`, `selectorRoots`, and `rewrites`
without `project` is fully explicit: Playwright settings do not resolve a
frontend app, so the entry can coexist with multiple `type: nextjs` projects.

`tests.playwright.apps.<name>.project` takes precedence over `rules[].projects`
when both are set. `frontendRoot`/`selectorRoots`/`rewrites`/`ignoreRoutes`
set here take precedence over both the resolved app's defaults and the
top-level `tests.playwright.frontendRoot`/`selectorRoots`/`ignoreRoutes`. A
Playwright project can exercise at most one app; binding it to two (via
conflicting `rules[].projects` lists, or a rule naming more than one app) is
an error.

`tests.playwright.projects` (the map of named Playwright-project test-file
policies) and `tests.playwright.apps` (this frontend-app binding) are
independent: the former scopes which test files belong to a Playwright
project, the latter answers which frontend app that project exercises.

## `testIdAttribute`

The attribute that `page.getByTestId(...)` resolves to when matching selector
coverage. Resolution order:

1. `tests.playwright.testIdAttribute`, if set.
2. The `use.testIdAttribute` read statically from the Playwright config.
3. Otherwise, the configured `selectors.testIds`.

Set this when your Playwright config's `testIdAttribute` is not statically
readable — for example when the config object is built by a helper function:

```ts
// playwright.config.ts — testIdAttribute is hidden inside the helper body
export default defineConfig(createPlaywrightConfig({ testDir: './e2e' }))
```

In that case `no-mistakes` cannot see the real attribute and would otherwise
report every `getByTestId` selector as uncovered. Declaring
`testIdAttribute: data-pw` (or relying on the `selectors.testIds` fallback) makes
coverage match `getByTestId('x')` against `data-pw="x"`. See
[`playwright-coverage`](../../rules/playwright-coverage.md).

## Selector wrappers

Declare a statically imported helper when one of its arguments carries the same
test ID as `getByTestId(...)`:

```yaml
tests:
  playwright:
    selectors:
      wrappers:
        - module: "@app/playwright-locators"
          export: getAsideLocator
          testIdArgument: 1 # zero-based: the second argument
```

With that configuration, an imported call such as
`getAsideLocator(page, 'save')` covers the same selector as
`page.getByTestId('save')`. `module` is a normal JavaScript module specifier.
The configured module and static import are compared through the request's
TypeScript and workspace resolver, including relative and NodeNext paths,
`baseUrl`/`paths`, package `imports`, and workspace package exports. This is
independent of npm, pnpm, Yarn, or Bun. External packages remain terminal
module identities; `no-mistakes` does not scan `node_modules` or inspect helper
bodies.

If two declarations resolve to the same imported export but disagree on
`testIdArgument`, that binding is ambiguous and does not create coverage.

Only static ESM named, aliased, default, and namespace imports are recognized.
The configured argument uses the same supported forms and interpolation
behavior as `getByTestId`: a string, a template literal, or a regular
expression. Identifier and call-expression values, CommonJS `require`, dynamic
imports, and shadowed local bindings do not create coverage.

## `tests.impact`

Opt-in knobs for the [`tests impact`](../cli/tests-impact.md) query. Both lists
default to empty, so without configuration `tests impact` is unchanged.

```yaml
tests:
  impact:
    alwaysIncludeTests:
      - "**/*.mock.test.*"
    registries:
      - "**/auth-gated-code-splitting.mts"
      - "**/*-registry.mts"
```

- `alwaysIncludeTests` — glob patterns for stub/mock test files that `tests
  impact` must always surface when they transitively import a changed file, even
  when a test-suite `exclude` glob would normally drop them from discovery. Use
  this for mock stubs (e.g. `*.mock.test.*`) that run in a separate project but
  still need updating whenever the file they stub changes. Keep the globs
  test-shaped — a broad pattern like `**/*` would make every transitively
  imported file look like a test.
- `registries` — glob patterns for hand-maintained registry files (lazy-import
  maps, code-splitting tables). When a changed file is imported by a file
  matching one of these globs, `tests impact` emits a `registry-hint` warning so
  you verify the registry entry is up to date. Prefix patterns with `**/` to
  match at any depth. The hint follows the dependency graph, so it fires when the
  registry's mapping is reachable — for example an exported map
  (`export const registry = { foo: () => import('./foo') }`). A fully private map
  reached only through dynamic key indexing
  (`const registry = {…}; export const load = k => registry[k]`) is pruned by
  reachability analysis and may not trigger the hint; export the map (or the
  loader's entries) for reliable detection.

## Swift

`tests.swift.packages` lists SwiftPM package roots explicitly. `no-mistakes` does
not infer repository-wide Swift packages. Swift test discovery reads each
configured `Package.swift`, discovers `.testTarget(...)` targets under
`Tests/<target>/**/*.swift`, and emits `swift test --package-path <package>
--filter <test-target>` execution targets.

`tests.swift.baseCommands` replaces that `swift test` argv for one declared
package. The value is an argv array, copied literally: spaces and punctuation
stay inside one argument, and the planner does not spawn the command. An
element that is only whitespace is empty and is rejected. Unknown keys under
`tests.swift` are rejected, so a misspelled `baseCommands` cannot silently fall
back to `swift test`. Keys must be entries of `tests.swift.packages` (a trailing
slash matches the same package). An omitted package, or an omitted
`baseCommands` map, keeps `["swift", "test"]`. Generated `--package-path` and
`--filter` arguments stay on `runnerArgs`.

```yaml
tests:
  swift:
    packages:
      - clients/android
      - clients/core
    toolchainVersion: "6.0"
    baseCommands:
      clients/android:
        - /opt/swift-6.3/usr/bin/swift
        - test
    xcode:
      projects:
        - path: ios/App.xcodeproj
          scheme: App
      workspaces:
        - path: ios/App.xcworkspace
          scheme: App
          testPlan: ios/App.xctestplan
      testPlans:
        - ios/App.xctestplan
```

`tests.swift.toolchainVersion` is an optional Swift toolchain version string
(`MAJOR`, `MAJOR.MINOR`, or `MAJOR.MINOR.PATCH`, such as `"6"`, `"6.0"`, or
`"5.10.1"`). When set, SwiftPM manifest discovery selects the same manifest
SwiftPM loads, checking `Package@swift-M.m.p.swift`, `Package@swift-M.m.swift`,
`Package@swift-M.swift`, and finally `Package.swift`. Invalid version strings
fail configuration loading. When omitted, `Package.swift` is preferred when
present, falling back to the highest-versioned `Package@swift-*.swift` for
graph/test discovery, while `swift-no-unguarded-darwin-import` routes packages
with version-specific manifests through `options.unanalyzable`.

When `swift-manifest-incomplete` names a folder, check its entry under
`tests.swift.packages` and the selected toolchain. That folder needs a
`Package.swift` or a matching versioned manifest. Other packages still load.

Names, dependencies and the `path:` of a `.package(...)` may use top-level string constants
(`let login = "Login"`, then `name: login`, `"\(login)Tests"` or
`login + "Tests"`). A call to a top-level function that returns `Target` or
`[Target]` is read as the targets it returns:

```swift
func feature(_ name: String) -> [Target] {
    [
        .target(name: name, dependencies: ["Core"]),
        .testTarget(name: "\(name)Tests", dependencies: [.target(name: name)]),
    ]
}

let package = Package(name: "Shop", targets: [.target(name: "Core")] + feature("Login"))
```

The function may have `let` constants before its result, default values, and
calls to other such functions. Arguments must be string literals, string
constants, or lists of literal dependencies. Both branches of `a ? b : c` count,
in a list of targets and in one of dependencies.

A function whose targets are all literals is always read, also when it collects
them in a `var` with `append` or `+=`, has an `if`, `guard`, `switch` or `#if`,
or is declared once in each branch of `#if`. All its targets count, whichever
branch runs.

Anything else that adds a target (a loop, `map`, a name or dependency list that
is computed or comes from an environment value, a parameter used in a function
with a `var` or a declaration in each `#if` branch, a `static func` on `Target`
with a parameter as the name) gives a `swift-manifest-incomplete` warning with
the file and line, because the tests of that target can be missing from the
plan. Write those targets and dependencies as literals.

A dependency name or a package path that only starts with a literal
(`.target(name: "Core" + edition)`, `.package(path: "../Modules/" + name)`) is
not used: it names something else. It gives the same warning, and so does a
`package:` of a `.product(...)` or a `name:` of a `.package(path:)` that is not
one literal or string constant. A target of its own package with that name
comes first; otherwise the product is looked up by its name in all local
packages, and that package goes by the name of its folder.

When only the `name:` of a `.product(...)` is computed, its `package:` is kept.
A file of the target that has `import ItemsUI` is then linked to `ItemsUI` in
that package, but a product that no file imports is not linked. A computed string
without a `package:` (`"Items" + suffix`), and a property of a literal
(`"Core".dependency`), give no package, so an `import` from another package is
not linked.

`tests.swift.xcode` opts in to Xcode projects (`.xcodeproj/project.pbxproj`,
parsed as an OpenStep property list), workspaces
(`.xcworkspace/contents.xcworkspacedata`, parsed as XML), and test plans
(`.xctestplan`, parsed as JSON). `no-mistakes` never scans the repository for
`.xcodeproj`, `.xcworkspace`, or `.xctestplan` files by default.

- `projects` lists `.xcodeproj` containers (`path`, optional `scheme`, optional `testPlan`).
- `workspaces` lists `.xcworkspace` containers (`path`, optional `scheme`, optional `testPlan`). Workspaces resolve referenced `.xcodeproj` projects and local SwiftPM packages.
- **Local packages:** The packages of a workspace, the packages its projects reference (`XCLocalSwiftPackageReference`, or a plain folder reference as Xcode wrote before version 15), and the local packages these depend on by `path:` load without being listed in `packages`. A linked product with no package of its own is looked up by product name among them. A product of a remote package links to a local package only when the folder has the name of the remote repository, because Xcode then uses the local copy. A product that no known package offers stays external. `swift-xcode-incomplete` reports a product offered by several local packages (all are linked), a product whose package could be read only in part (the targets that were read are linked), a product that is missing while the products of a package could not be read, and a package reference the project does not define. A product counts as read when its name and `targets` are string literals or top-level string constants.
- `testPlans` lists `.xctestplan` files. Targets marked `enabled: false`, targets omitted from a bound plan, and classes/methods excluded by `selectedTests` or `skippedTests` (with `skippedTests` overriding `selectedTests` when both are present) are excluded from runnable test targets; changes to `.pbxproj`, `.xcworkspacedata`, or `.xctestplan` files propagate through `SwiftPackageDependency` edges.
- **Test plan inference:** When a container omits `testPlan`, `no-mistakes` infers a plan once per project or workspace from all of its member projects and applies that plan to every member (matching explicit `testPlan`). A configured plan matches a container when any of its target entries has a `containerPath` pointing to the container or one of its member projects; a plan whose entries omit `containerPath` is inferred only when exactly one configured container has no explicit `testPlan` and at least one entry matches a test target in that container. If more than one configured plan could apply, or a plan without `containerPath` is ambiguous or unmatched, `no-mistakes` does not guess—it keeps tests selected and reports `swift-xcode-incomplete`.
- Runnable targets emit `xcodebuild test` (`-project` or `-workspace`, `-scheme`, optional `-testPlan`, and `-only-testing:<Target>` narrowed to `-only-testing:<Target>/<Class>` or `-only-testing:<Target>/<Class>/<Method>` when `selectedTests`/`skippedTests` narrows a class). Custom argv per container can be declared in `tests.swift.baseCommands` keyed by the container path.
- Missing, unreadable, or malformed `.pbxproj`, `.xcworkspacedata`, `.xcscheme`, or `.xctestplan` files, unsupported `sourceTree`/location schemes or filter entries, and missing/ambiguous schemes or test plans are reported as `swift-xcode-incomplete` warnings rather than silently skipped, keeping affected tests selected.

Use `tests.swift.projects` when a package needs named include/exclude policies.
Project aliases affect discovery, while runnable Swift filters remain SwiftPM
test targets derived from the selected test file. A declared package matches
when the project key equals that package, or when an include is that package
or starts with its path followed by `/`. A leading `./` on the include or the
package is ignored, except for the package `.`, which a `./` include matches.
The longest match wins, so a key
equal to a shorter package still yields a longer package that the include
reaches. A key that equals a declared package keeps that package even when
every include lives outside it, and does not fall back to the first package.
A wildcard inside the package segment, such as `clients/core*/Tests/**`, does
not match. The first package is the fallback only when the key is not a
declared package and no include matches a package boundary. An empty or `/`
package matches every include on the root boundary.

When native tests are discoverable but the source/project change cannot be
traced, `tests plan swift` falls back to framework-scoped discovered tests and
sets `fallback_triggered`/`fallback_reason`.

Cargo execution selectors are resolved from visible `Cargo.toml` package and
target tables rather than directory names. Custom `lib.path`, `[[bin]]`, and
`[[test]]` paths, `autolib`/`autobins`/`autotests`, and target `test = false`
control discovery. Required-feature targets are conservatively omitted because
the planner does not infer feature activation. Shared source directories that
cannot identify one target produce `cargo-target-unresolved` warnings and no
command. Explicit `tests.rust.packages` continues to enable the documented
package-scoped source fallback; packages without configuration do not gain that fallback.

Visible exact Cargo target entries outside their declaring package directory
retain that declaring package and selector. When several selected packages
declare the same entry, all enabled targets are returned deterministically.
Configured package scopes still apply to the declaring packages; external
entries do not make neighboring helpers or other packages eligible.

## HTTP client helpers

Configure imported clients whose calls use a static URL so page fetches can be
connected to backend route handlers and their dependencies:

```yaml
tests:
  playwright:
    httpClientHelpers:
      - module: "@/lib/api/client"
        export: serverApi
        method: get
        urlArgument: 0
```

Use the exact import specifier for `module` and `export: default` for a default
import. `method` is the JavaScript member name. Both `serverApi.get(...)` and
`serverApi["get"](...)` use the same configuration. The uppercase form of
`method` matches the HTTP verb. `urlArgument` is a zero-based argument index
and defaults to 0.

For an imported function set `function: true`. Use `method` for the verb
or supply `methodArgument` for a zero-based argument holding the verb.
For example, the following declaration matches a renamed import of
`send` called as `dispatch("POST", "/items/7")`.

```yaml
tests:
  playwright:
    httpClientHelpers:
      - { module: "@example/transport", export: send, function: true, method: request, methodArgument: 0, urlArgument: 1 }
```

Use the module specifier at the call site, including an alias, barrel or
workspace package. A dynamic method keeps every candidate verb. Read
`server related` and `server edges` diagnostics before assuming a route
has no callers. Missing helper configuration alone emits no warning.

These declarations apply across Next.js apps. The dependency graph matches
static, root-relative URLs — including template literals with a static
root-relative path prefix (such as `` `/v1/orders/${id}` `` matching
`/v1/orders/:id`) and same-file `const`-bound URLs — against the method and
path of routes from [configured server projects](projects.md). A helper call is
skipped when the URL is a non-`const` variable, a template literal with no
static path prefix (such as `` `${baseUrl}/v1/orders` `` or `` `/${id}` ``),
missing or another unsupported form, preceded by a spread argument, or
absolute, protocol-relative, or otherwise not root-relative. Playwright plans
report these calls by file, line, and reason when a discovered spec reaches the
call's file or that file changed.

Barrel modules that re-export API clients are traced by the export each page or
spec actually imports, so changing one backend route selects only specs that
use the client calling that route.

The same holds for an ordinary client module. When a helper call sits inside
an exported top-level `function` or `const` that nothing else in the module
references, the `http-call` edge starts at that export (`client.ts#getUser`).
The function may be the initializer. It may also be the first argument of a
call that defers it: React's `cache`, `unstable_cache` from `next/cache`, or
a function in the same file that returns its argument or returns a function
which calls or returns it, as in
`export const getUser = cache(async () => client.get("/user"))`.
For a named function expression such as
`export const getUser = function loadUser() { ... }`, the export is `getUser`.
Any other call keeps the whole module, because a plan prefers a test too many
to a missed one. That includes `IDS.map`, `.then`, `setInterval`,
`store.subscribe(async () => client.get("/sync"))`, a wrapper that calls its
argument (`return load()`), a call that receives a name (`cache(loadUser)`),
and a nested call.
A backend change then selects importers of that export, including clients
that make their own HTTP calls. Importers that cannot be narrowed keep the
whole module:
namespace imports, dynamic imports, and side-effect imports. A named
`export { name } from "./source"` on a module that does not bind `name` and
does not run code while it loads relays only that name, so a page that
imports a different export drops out of the plan. When that source is itself
a barrel, the plan keeps the whole file. The whole module stays
selected when the module binds the name, when it runs code at load, or when
the re-export is `export *`. A spec that reaches that re-export is still a path
to the change, including when the page imports the mixed module through a
folder barrel, so the plan does not warn `playwright-backend-unreachable` while
selecting it. A repository with no pure barrel still keeps every importer of
a changed client file. An unread `goto` that can open the page still warns
`playwright-navigation-unresolved`. A type-only `import("./client").Name` names that
type, so a page that only uses it drops out of a plan for a different export.
Through a pure barrel, a type-only `import("...").Name` keeps the whole file.
A runtime `import()` of the same module keeps the page, and a type reference
with no proved name keeps the whole module. Calls at module top level, inside a class or
object member, or inside a function that another declaration references (an
internal helper, or `export { fn }`) also keep the whole-module edge. Other
module edges stay whole-module. A module gains export nodes when it holds an
http-linked export or only re-exports one.

Matching ignores query strings and fragments on request URLs. A `:name?`
in a server route accepts zero or one path segment. A final
`:name*` accepts zero or more segments, and `:name+` accepts one or more.
A plain `:name` takes exactly one segment.

### Go build and workspace scope

```yaml
tests:
  go:
    modules: [app]
    workspace: true
    build:
      goos: linux
      goarch: amd64
      tags: [ink]
```

Set `workspace` to add root `go.work` use entries to `modules`. Keep paths
inside the repository. Omit `build` to retain imports across build variants.
With `build`, provide both target names and list additional tags explicitly
(including compiler, release or cgo tags when needed). This filters graph
inputs, Go test discovery, and Go fallback checks. Unreadable or malformed
constraint files stay in test discovery and fallback checks, but are left out of
graph edges and reported. When `--base` or a unified diff (`--diff`, `--diff-stdin`, or `--diff-command`)
is given, a file whose build constraints excluded it only after the edit still
triggers Go fallback; bare `--changed-file` runs without `--base` or a diff
evaluate only the current file's constraints. Run selected packages with the same Go environment and tags.

Run the Go commands of `tests plan`, `tests targets` and `impacted-checks` from
the repository root. Test discovery under a parent module stops at a nested
`go.mod` unless the root `go.work` lists that module. To keep the nested module’s
tests, add the module to `tests.go.modules` or to a `use` directive in the root
`go.work`. A module in a subfolder gets `go -C <module> test ./<package>`,
which needs Go 1.20 or later. When the root `go.work` lists the module, the
command is `go test ./<module>/<package>`, with or without `workspace`. In JSON,
run `base_command` and `runner_args` from the root too, not from the folder in
`config`.

For the plan warning `go-module-not-in-go-work`, add a `use` entry for the module
to the root `go.work`, or run the command with `GOWORK=off`. Go refuses the tests
of a module that this file leaves out. For `go-work-unreadable`, fix the file: Go
refuses every command while it is invalid. `--format commands` prints both
warnings on `stderr`. `tests targets go` gives neither.

A changed non-test file selects the tests of its own package, in `package cart`
and `package cart_test`, and the tests of the packages that import it.
`dependents` also follows package-level functions, types, variables and constants,
exported or not, between the files of one package. An unexported field or method reached as
`value.name` adds no `go-ref` edge, so search for it with `rg` when you need the
files that use it; the package's tests are still selected.

A test can start a Go program without importing it, for example with
`exec.Command("go", "run", "../cmd/server")`. So when the changed file is in
`package main`, or a `package main` reaches it through imports, two kinds of tests
do not narrow the plan: those of the file's own package and those in
`package main` or `package main_test`. With no other test found, the plan adds
the tests of every configured module that holds the file or such a program.
`fallback_reason` names the programs. This includes a program with
`//go:build ignore`; set `build` to leave it out. To keep a plan narrow, test the
package from another package that imports it. With `--global-config-fallback true`
a changed file whose own module has no test runs every Go test. A program whose
module has no test adds nothing.

One other test is enough to keep the plan narrow, and an end-to-end test is then
not selected. Neither is one in a configured module that holds neither the file
nor a program that uses it. Run such tests in a job of their own when every change
must run them.
