# `test-no-unmocked-dynamic-imports`

Requires dynamic imports reachable from tests to be mocked.

```yaml
tests:
  vitest:
    projects:
      unit:
        include: ["src/**/*.test.ts"]
rules:
  - rule: test-no-unmocked-dynamic-imports
    tests:
      vitest: [unit]
```

Counterexample: a test reaches `await import("external-lib")` without a manual
mock.

Fix: add a manual mock, make the dependency static, or narrow the rule target.

## Bun

A Bun test can register a replacement before calling a lazy loader.
A named import, an alias such as `import { mock as stub } from "bun:test"`,
and `import * as bun from "bun:test"` identify the runner. A local object
with a method called `module` does not.

```ts
import { mock, test } from "bun:test";
mock.module("./dep", () => ({ a: 2 }));
test("loads the replacement", async () => { await import("./dep"); });
```

Moving the import above `mock.module` leaves it uncovered. A top-level
`vi.mock` from `bun:test` is hoisted. A matching Bun preload runs before
the test module. A direct registration in a `describe` body runs during
collection, so even a sibling declared earlier sees it when its tests run.
A `beforeAll` or `beforeEach` hook covers only tests in its suite and nested
suites. A mock inside one test does not cover a sibling test.

Each use of a lazy loader needs a replacement before it starts. Two tests
can each register a replacement before calling the same loader.
When a module exports independent loaders, each import needs coverage
only at calls that can reach it. Mocking A before calling `loadA` and B
before calling `loadB` covers both. A computed lookup can still reach
either loader. The rule skips the original module and its own imports when
every reachable load is a mocked `import()`, whether written in the test
or in a loader in another module. For example, registering a mock for
`./a` before calling `loadA()` covers the loader’s `import("./a")`.
A static import, an earlier call to `loadA()`, or a load whose coverage
cannot be established keeps the original module in the scan.

A static setup import in a test or preload registers its top-level mocks
before the importer runs. Earlier dependencies can still load real code.
An unreadable preload target makes coverage uncertain. Named tests and
hooks use their registration scope. A direct call outside that scope
still needs its own coverage.

The rule skips an unused loader only when it can account for every
reference. For example, `void load` discards a binding, while storing
`load` in an object can let another module call it.
A directly called setup helper counts at its call site.
A conditional registration or an unfinished async setup can leave the
order uncertain. The rule then uses the configured `unanalyzable` behavior.

A loader or immediately invoked helper called while a static dependency
initializes can start the import before the test module runs. A registration
in that test module is then too late. When asynchronous evaluation makes
that order uncertain, the rule uses the configured `unanalyzable` behavior;
it cannot reconstruct arbitrary call order across modules.

Use a literal package name, relative path or tsconfig alias and a factory.
An unreadable registration produces an `unanalyzable` diagnostic. Put
registrations that must precede module initialization in a preload listed
in `[test].preload` in `bunfig.toml`. Use repository scope or select named
Bun projects with `tests.bun` (see [Bun projects](#bun-projects)).

## Typed Vitest/Jest mock specifiers

Vitest and Jest support type-safe mock specifiers written as
`vi.mock(import("./dependency"), factory)` (and `vi.doMock(...)`); the same
forms are also recognized for `jest.mock(import("./dependency"), factory)`
and `jest.doMock(...)`. The `import(...)` here is a type carrier for the
mocked module's shape — it is not a runtime dynamic import. The rule
recognizes a bare `import(...)` used as the first argument of
`vi.mock` / `vi.doMock` / `jest.mock` / `jest.doMock` the same way it
recognizes a string-literal specifier: it covers the dependency and is never
itself reported as an unmocked dynamic import.

```ts
vi.mock(import('./dependency.mts'), () => ({
  run: () => 'mocked',
}))
```

A genuine dynamic import written inside the mock factory body is still
discovered and checked as usual:

```ts
// The type carrier `import('./dependency.mts')` is covered, but
// `import('./lazy.mts')` inside the factory must also be mocked.
vi.mock(import('./dependency.mts'), () => import('./lazy.mts'))
```

Mocks registered in a statically imported test helper also cover that test's
dynamic imports, including helpers imported through another helper. The mock
specifier is resolved relative to the helper that declares it. A helper that
the test never imports, imports only as a type, or loads lazily does not
register its mock for that test. Mock coverage stays scoped to each test;
dynamic imports inside an imported helper's mock factory remain checked.

For a Vitest project defined through an imported config module, declare its
setup modules explicitly under `tests.vitest.projects.<name>.setup_files`:

```yaml
tests:
  vitest:
    projects:
      web:
        include: [web/**/*.test.tsx]
        exclude: [web/**/*.integration.test.tsx]
        setup_files: [web/test-helpers/vitest.setup.web.mts]
```

Setup paths are repository-root-relative. Setup mocks, including mocks in
statically imported setup helpers, apply only to the project's matched tests.
Setup files are processed in their declared order. A mock from a statically
imported helper does not apply if another helper's mock prevents it from loading.
CommonJS helpers loaded through unconditional top-level literal `require()`
calls are included. Calls behind skipped or unknown conditions, such as
`false && require('./mock-helper')`, do not supply mock coverage.
The same applies to loop binding defaults and assignment targets when the
loop has no iterations, and to a `do...while` test skipped by an early `break`.
Tests of `do...while` loops with simple, normally completing bodies execute
at least once, so their unconditional literal `require()` helpers do supply
coverage. Unknown nested loop, label, switch, or exception-handling completion
remains conservative.
The first `switch` case test executes even when a `default` label comes first;
later case tests can be skipped after a match. Statically truthy BigInt values
such as `1n && require('./mock-helper')` execute the helper, while `0n` skips it.
When a helper has a recoverable parse error, recovered eager `require()` facts
still guide nested helper traversal; the parse diagnostic remains visible.
In a non-strict CommonJS script, the single-identifier Annex B
`for (var key = require('./helper') in object)` initializer runs before
checking for keys, so its helper can supply
mock coverage. A condition inside that initializer still guards its own call;
binding defaults and assignment targets remain per iteration.
`require.resolve()` does not execute a helper.
For a test matched by multiple selected projects, the rule checks its dynamic
imports in each project context. A mock from one project's setup does not
cover another project's execution. Matching Vitest and Jest runner configs are
also separate executions: setup mocks from one config or runner do not cover
another. A Vitest-only or Playwright-only rule target does not inherit Jest
setup mocks.
An application scope such as `projects: [webapp]` intersects an explicit
`tests.vitest: [web]` selection; it does not add other Vitest projects whose
include patterns also match the same test.
When both Vitest and Playwright select the same test, its Playwright execution
is checked without Vitest setup mocks. Repository and application scopes also
preserve each matching configured Playwright project without an explicit
`tests.playwright` rule selector. Recovered Vitest setups follow the
effective project's inheritance: `extends: true` inherits root setups,
independent project config files and `extends: false` do not, and an explicit
empty `setupFiles` list clears inherited setups.
A Playwright-only target leaves unrelated Vitest configs unparsed, so an invalid
Vitest config does not suppress findings from the selected Playwright project.
Implicit `vitest.workspace.*` and `vitest.projects.*` catalogs supply project
matchers and setups, taking precedence over `vitest.config.*` during discovery.
Recovered named projects remain separate executions even when only some of
them have explicit project policies.
Setups come from every form in
[Vitest config forms](../tests.md#vitest-config-forms), including `mergeConfig`
with an imported base and callbacks with parameters. When part of a config is
not read, the setups of the read parts still count, and the check lists the
config under `incomplete` with its line. A test that only the unread part can own
is not judged, because its setups are not known. The same holds for every test of a
project whose `exclude` list changes after its first value, because Vitest may leave
the test out. Declared `tests.vitest.projects` do not
clear that entry, because this rule still needs the config's setups; write the
config in a form that is read. Comments and strings do not declare setups.
Repository checks also preserve unnamed Vitest executions independently.
Explicit Vitest configs do not suppress automatic Jest config discovery.
An explicit named policy replaces the recovered project's include/exclude
matcher while retaining its runner setups. Broad checks include explicit
project matchers even when their test filenames use custom conventions.
Explicit runner configs use their directory's TypeScript aliases, including
when that directory is outside a declared workspace.
Explicit setup declarations also create canonical `VitestSetup` dependencies,
so changes to a setup module or its imports select the matching project's tests
in test planning and impact reports. Project exclusions remain in effect.
Configuration loading rejects empty, absolute, and parent-relative setup paths
for checks, planning, and impact, even when this rule is not enabled.
Setup declarations retain the effective policy config's path, including
`--config` overrides, so unrelated default configs do not trigger those tests.
A project declaring `setupFiles` needs a nonempty `include` matcher at
configuration load. If a declared setup file is missing from the prepared
inputs, aggregate `check` records the application error in `incomplete`.

Caveat: only the bare `import(...)` form is recognized as a type carrier. A
TS-wrapped specifier, e.g. `vi.mock(import('./dependency.mts') as unknown, factory)`,
is not recognized and is still treated as an unmocked dynamic import.

## Why and when

Use this rule when tests should not accidentally load real optional, network,
filesystem, or environment-dependent modules through a dynamic import.

## What it catches/requires

Every dynamic import reachable from a selected Vitest, Jest or Bun test must have a
recognized mock. Static imports and the documented bare typed mock specifier
forms are not findings.

A mock factory replaces the mocked module's body. Dynamic imports in modules
reachable only through that body are therefore not checked for that test. If
the test also imports a descendant through an unmocked path, its dynamic
imports remain reachable and must be mocked. Each test uses its own resolved
mock set, including setup and manual mocks.
Mocking a dynamic target in one test does not cover the same source import
when another selected test reaches it without that mock.

## Options and defaults

There are no rule-local options. The rule target determines the test universe
and mock semantics. `tests.vitest` and `tests.playwright` name runner projects.
There is no `tests.jest` target: use `scope: repository` or `projects`, which
also check the tests of discovered Jest configs.

`projects: [web]` without `include` or `tests:` checks the test files of that
project: files that a runner config or a runner project policy matches, and
files with a default Vitest or Jest test name. Production files of the project
are not checked.

`include` on such an entry replaces that selection: only the named files are
checked. To add a file that neither matches, write a second entry with the same
`projects` and that `include`:

```yaml
projects:
  web:
    root: web
rules:
  - rule: test-no-unmocked-dynamic-imports
    projects: [web]
  - rule: test-no-unmocked-dynamic-imports
    projects: [web]
    include: ["src/a.check.ts"]
```

`check` runs each entry on its own, so an entry's `exclude` removes files from
that entry only.

Each runner project's matcher counts on its own. A file that a Vitest config
excludes is still checked when a Playwright project includes it.

A rule entry selects files for this rule only. Its `projects`, `include`,
`exclude`, and `tests:` never change which files other rules and commands, such
as `tests plan` or `dependents`, treat as tests.

When multiple Vitest projects are selected, each project's `include` and
`exclude` patterns describe one execution. A test excluded by one project is
still checked if another selected project runs it. A test excluded by every
selected execution is skipped. Rule-level `exclude` patterns apply to all
executions. An application `include` or code-project scope still limits the
selected execution, and each execution uses its own setup files when deciding
whether a dynamic import is mocked.

## Analysis

### Effort

- Supports `low` and `max` (default `max`). **Max**: walks setup files for every mock-registration shape. **Low**: accepts only top-level static imports, literal `vi.mock` / `jest.mock`, and literal top-level `require()`, and routes other setup-reachability shapes to `unanalyzable`. No partner rule is required.

`effort: max` is the default. It preserves the setup walk above, including
conditional eager `require()`, `vi.doMock` / `jest.doMock`, `jest.setMock`,
`jest.unstable_mockModule`, and the other execution shapes that supply mock
coverage.

At effective `effort: low`, setup reachability accepts only three forms:

- a top-level static import, including a statically imported setup helper
- a `vi.mock` or `jest.mock` call whose specifier is a string literal,
  including a nested call and a typed `import("./literal")`. Nested calls stay
  accepted because mock registration is hoisted, matching `effort: max`. A
  non-literal specifier is unanalyzable
- a top-level literal `require("...")` or `require('...')` in the setup file
  or in a helper reached through an accepted edge

```ts
import "./static-helper.mts";
vi.mock("./direct-target.mts");
require("./require-helper.cjs");
```

Every other setup-reachability shape is unanalyzable. That includes a
non-literal `vi.mock` or `jest.mock` specifier, an aliased call such as
`const { mock } = vi`, a computed `vi["mock"]` or `jest["mock"]` call,
`module.require()`, an aliased `require` such as `const alias = require`,
`import name = require("...")`, a conditional, sequence, `void`, or nested
`require()`, a runtime `import()`, and `vi.doMock`, `jest.doMock`,
`jest.setMock`, or `jest.unstable_mockModule`.
`require.resolve()` is not a reachability shape. The diagnostic names the
rewrite:

```text
src/setup.mts:12: setup reachability is unanalyzable at effort low; use a top-level static import, a vi.mock or jest.mock call, or a literal require() in the setup file
```

The shared `unanalyzable` policy controls that diagnostic: `report` fails,
`advise` emits a non-failing advisory, and `ignore` skips it. The rejected
shape is not mock coverage under any of those policies. A dynamic import that
was mocked only by that shape remains a finding, including when the shape
itself is advised or ignored.

These syntax proofs do not require a companion rule. Aggregate `check` runs
applications independently, so a low-effort application keeps its setup
policy alongside a max-effort application. In a shared strict execution
of multiple applications, a max-effort application keeps the shared setup
analysis at max.

Suppress a low-effort shape on its own line:

```ts
// no-mistakes-disable-next-line test-no-unmocked-dynamic-imports
import("./dynamic-helper.mts");
```

### Unanalyzable inputs

A nonliteral runtime `import()` specifier, or an unresolved literal import
without a matching mock, produces an ordinary finding. The shared policy
below controls low-effort setup diagnostics and unreadable Jest matchers.

- Jest configs are read as `tests plan jest` reads them: a literal, a constant such
  as `const patterns = ["**/*.check.ts"]`, and a plain assignment such as
  `config.testMatch = ["**/*.check.ts"]` all name tests. An assigned matcher or setup
  file is added to those in the object.
- An option that is written but cannot be read follows `options.unanalyzable` at any
  effort, once for each config, such as
  ``jest.config.js:1: Jest `testMatch` is unanalyzable``. Two rule entries give one
  config two findings only when they lose different things. An entry with `tests:`
  does not read Jest configs. These options are reported:
  - `testMatch` or `testRegex`, such as `process.env.PATTERNS.split(",")` or an
    assignment in an `if`, or a literal `testMatch` using unsupported glob syntax
    (such as `!(...)`, brace ranges, or nested extglobs). Fix: write the patterns
    as a literal list in supported glob syntax.
  - `setupFiles` or `setupFilesAfterEnv`, such as a list with `.filter(Boolean)` or a
    spread of another object's option. Read are strings, constants, a spread of a
    constant list, `require.resolve("./setup.js")` and `path.join(__dirname, "setup.js")`.
    Fix: write the files as a literal list.
  - `rootDir`, when a matcher, `roots` or a setup file is relative to it. Read are a
    string, `__dirname`, `import.meta.dirname`, the usual ESM definitions of `__dirname`,
    and `path.join` or `path.resolve` of that folder and strings. Fix: write a string.
  - a config that does not parse, such as broken JSON.
- A test that such a config may name is not checked while the config finding is
  reported, when the config has setup files and no other config names the test, also
  with `projects` or `include` on the entry. The finding is on the config, never on an
  import that a setup file may mock. With `unanalyzable: ignore` or a disable comment
  on the config finding, those tests are still judged.
- `<rootDir>` is the config's `rootDir`, resolved from the config's folder, and
  that folder without one.
- Without a written `testMatch` or `testRegex` in any Jest config and without a Vitest
  `include`, tests with default names are checked everywhere. Otherwise, a Jest config
  without a matcher keeps the default names in its own folder.
- An entry with `projects` reads a config when its `rootDir`, or without one its
  folder, is inside a project root or contains one. It also reads a config whose
  `rootDir` cannot be read, since that can name any folder. An entry with
  `include` does not select by the matcher, so it reports only a config that names
  setup files: their mocks may not apply to the tests that config names.
- When the config is only partly read, such as an async function with several
  statements, `mergeConfig(base, {...})`, a spread or project from a call,
  nested `Object.assign(config, {...})`, or assigned `projects` or `roots`, the
  `testMatch`, `testRegex`, `rootDir` and setup files of every object in the
  config file apply together. Two different `rootDir` values in it are reported.
  Top-level `Object.assign(config, {...})` statements are read in place.
- When `roots` cannot be read, or the config is only partly read, a matcher without
  `<rootDir>` names tests anywhere in the analyzed root.
- Setup files next to `projects` (inline, path, or glob) do not run in those
  projects, as in Jest. Write them in each project's config.
- A matcher that comes from a `preset`, an external/`node_modules` factory, an
  unreadable factory return, or a `package.json` that is not listed in
  `tests.jest.configs` is not read and not reported. Local imported configs and
  local factories with readable returns are followed. Write `testMatch` in the
  Jest config when a matcher cannot be read statically.

- Inputs this rule cannot prove (at low effort, a non-literal `vi.mock` specifier, an aliased or computed mock call, `vi.doMock`, `module.require()`, or a runtime `import()` in setup) follow `options.unanalyzable`:
  - `report` (default): fails as a finding, e.g. `src/setup.mts:12: setup reachability is unanalyzable at effort low`.
  - `advise`: a non-failing advisory.
  - `ignore`: omitted.

  Definite violations remain findings under every policy.

## Valid example

```ts
// src/index.test.ts
vi.mock("external-lib", () => ({ run: vi.fn() }));
const module = await import("external-lib");
```

## Counterexample

```ts
// src/index.test.ts
const module = await import("external-lib");
```

## Fix

Add a manual mock, make the dependency a static import when appropriate, or
narrow the rule target to tests whose dynamic boundary is intentional.

## Suppression

Use `no-mistakes-disable-next-line test-no-unmocked-dynamic-imports` for one
known integration test. Prefer a mock or explicit test-project scope.

## Related rules

[`test-no-dependency-pins`](test-no-dependency-pins.md) avoids brittle version
assertions; [`vitest-project-mapping`](vitest-project-mapping.md) ensures each
selected test has one Vitest owner.

## Invalid UTF-8

Vitest and Playwright config text this rule reads is decoded lossily, so include patterns next to a stray byte are still applied. A config that cannot be read for any other reason fails the check as a read error.

## Workspace entry selection

A TypeScript path can point to source while the test runner loads a built
package. Vitest applies `test.alias` before `resolve.alias` for imports.
The first matching exact key or slash prefix wins. Within one object, a
repeated key keeps its position and takes its last value. CommonJS
`require("@thistle/sprig")` bypasses Vitest aliases.

Jest uses `moduleNameMapper`. If the selected package entry loads
`import("./pollen.js")`, mock that dependency even when the TypeScript
source has no dynamic import.

An uncertain mapping produces `unanalyzable` on line 1 of the importing file with
“Cannot determine whether the runner loads a workspace entry”. Replace a
computed alias such as `alias: makeAliases()` with a literal mapping that
matches the intended test target, for example
`resolve: { alias: { "@thistle/sprig": "./packages/sprig/src/index.ts" } }`.

## Bun projects

Select a named project with its own include and exclude patterns.

```yaml
tests:
  bun:
    projects:
      unit:
        include: ["**/*.test.ts"]
        exclude: ["vendor/**"]
rules:
  - rule: test-no-unmocked-dynamic-imports
    tests: { bun: [unit] }
```

The runner key resolves the project name even when Vitest also defines
`unit`. A named, renamed or namespace import from `bun:test` and a global
`test` all use the same file selection. If a declared project matches no
files, check its include and exclude patterns. For an unknown project,
correct the name or declare it under the selected runner.

A repository or project entry keeps its matching Vitest and Jest runs when
another entry selects Bun. Each run must mock the import independently.
A test that imports `bun:test` and is selected only through `tests.vitest`
or `tests.playwright` still uses matching Bun preloads.
