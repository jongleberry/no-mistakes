# `test-no-unmocked-dynamic-imports`

Requires dynamic imports reachable from tests to be mocked.

Counterexample: a test reaches `await import("external-lib")` without a manual
mock.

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

Two tests can each register a replacement before calling the same loader.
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

A named Bun project selects its own test files, including tests that use globals.
A Vitest project with the same name can cover different files. For example,
a Bun-only check skips a file that belongs only to Vitest.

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

Vitest coverage patterns do not make a source file a test. If a test mocks a
dynamic import in that source, including the source in coverage does not
create a second, unmocked execution. Type tests and benchmarks count under
their own suite patterns.

Scoping the rule to a project limits which tests it checks. Production files of
that project stay production files, for this rule and for every other rule and
command.

A test that no matcher names would go unchecked without a word, and a mock in an
unread setup file would look like a missing one. So a Jest matcher, setup file or
`rootDir` that is written but cannot be read is reported, and so is a config that does
not parse. The imports of its tests are not judged when it has setup files.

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

## Related rules

[`test-no-dependency-pins`](test-no-dependency-pins.md) avoids brittle version
assertions; [`vitest-project-mapping`](vitest-project-mapping.md) ensures each
selected test has one Vitest owner.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/test-no-unmocked-dynamic-imports.md).
