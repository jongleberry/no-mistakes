# `test-no-unmocked-dynamic-imports`

Requires dynamic imports reachable from tests to be mocked.

Counterexample: a test reaches `await import("external-lib")` without a manual
mock.

## Why and when

Use this rule when tests should not accidentally load real optional, network,
filesystem, or environment-dependent modules through a dynamic import.

## What it catches/requires

Every dynamic import reachable from a selected Vitest or Jest test must have a
recognized mock. Static imports and the documented bare typed mock specifier
forms are not findings.

A mock factory replaces the mocked module's body. Dynamic imports in modules
reachable only through that body are therefore not checked for that test. If
the test also imports a descendant through an unmocked path, its dynamic
imports remain reachable and must be mocked. Each test uses its own resolved
mock set, including setup and manual mocks.
Mocking a dynamic target in one test does not cover the same source import
when another selected test reaches it without that mock.

Scoping the rule to a project limits which tests it checks. Production files of
that project stay production files, for this rule and for every other rule and
command.

`<rootDir>` in a Jest config's matchers resolves against the config's literal
`rootDir`, as Jest resolves it, including the `__dirname` and
`path.join`/`path.resolve` forms in both module systems. Each inline project
in `projects` reads against its own `rootDir`, or the config file's folder
when it writes none. A `rootDir` that cannot be read is never guessed: the
config is not used, and it follows the rule's `unanalyzable` option when a
pattern uses `<rootDir>`. Scoped to `projects`, the rule reports only a config
that can name a test inside the scope which no readable config checks.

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
