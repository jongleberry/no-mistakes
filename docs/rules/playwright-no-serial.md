# `playwright-no-serial`

Reports explicit Playwright settings that force serial execution. Independent
tests can run concurrently and expose conflicts in shared state.

## Why and when

Enable the rule to catch suites that only pass with one worker or in a fixed
order.

## What it catches

- `test.describe.configure({ mode: "serial" })` and `test.describe.serial()`,
  including local fixtures statically extended from Playwright's `test`.
- `workers: 1` and `fullyParallel: false` in Playwright configuration or an
  inline project. A static one-worker branch such as
  `workers: process.env.CI ? 1 : undefined` counts because CI still runs
  with one worker. An unresolved worker count such as `getCount()` goes
  through `unanalyzable` because the rule cannot rule out a single worker. Use a reasoned project or path allowlist entry when a
  shared CI resource requires serial execution.

## Valid example

```ts
// playwright.config.ts
import { defineConfig } from "@playwright/test";

export default defineConfig({ fullyParallel: true, workers: 4 });
```

## Counterexample

```ts
// checkout.spec.ts
import { test } from "@playwright/test";

test.describe.configure({ mode: "serial" });
test.describe.serial("checkout", checkoutCases);
```

## Limits

The rule reads configuration objects exported directly or via a local
constant, and every argument of `defineConfig`. Local `const` bindings are also
followed for `workers`, `fullyParallel`, and `test.describe.configure(...)`
(including conditionals and spreads); unreadable arguments to
`test.describe.configure(...)` are skipped like unreadable `defineConfig`
arguments. As in Playwright, a later
argument wins, and projects with the same name are one project. An argument that
the rule cannot read, such as an imported base, is skipped, so its settings need
a separate review. A conditional between two configs or `projects` lists is
judged once for each branch, because a suite that is serial only in CI still hides conflicts there.
Conditions with the same text count as one condition, so a condition that changes
between two reads is not covered. Nested conditionals carry each branch's condition
into inner branches, and a nested condition that cannot be compared safely (such as
a call expression or reassigned binding) is reported through `options.unanalyzable`
instead of as an ordinary finding.
The rule also reads statically identifiable calls to Playwright's `test`. Local imports, re-exports, static `test.extend()` chains, repository-local
wrapper functions that return their argument or its `.extend(...)` result, and
repository-local factory functions that return Playwright's `test` or its
`.extend(...)` result can identify that binding. Set `tests.playwright.configs` for custom config names.
Use `include` for calls outside `.test` and `.spec` files and `__tests__`
directories. When set, `tests.playwright.testInclude` selects the files for
Playwright calls. `tests.playwright.testExclude` excludes Playwright calls.
When a spec calls `<binding>.describe.configure(...)` or
`<binding>.describe.serial(...)` on an imported binding that cannot be resolved
to Playwright's `test` (such as an opaque wrapper, an ambiguous or cyclic
export, or an unrelated imported object with a `.describe.configure` method),
a call setting `mode: "serial"` or invoking `.describe.serial()` produces an
`incomplete` entry naming the file, line, and binding. [Serial candidates](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/crates/no-mistakes/src/codebase/rules/test_reliability/ast/calls.rs#L147-L172) and [unresolved receivers](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/crates/no-mistakes/src/codebase/rules/test_reliability/findings.rs#L51-L59). Add the export to
`options.fixtures` if it is a Playwright fixture, or exclude/suppress the file
if it is not. The rule also records `incomplete` when it can find Playwright
provenance but cannot resolve the whole receiver, for example through later
assignments, a loop binding, arguments to a local function, an initialized
class field, a mutable or destructured fixture export, or a factory call with
an untraceable argument or return branch. A missing initializer or unknown
branch preserves provenance from another path, including through imports and
re-exports. A configured fixture establishes the identity of an imported
export. Local choices, later assignments, and wrappers applied at the call
site still need to preserve that identity. The rule reports a malformed
fixture module at the importing spec, including through re-exports, wrappers,
and entries in `options.fixtures`. Computed
configuration, omitted options, and CLI worker flags
need separate review. An unreadable or malformed selected test or config also
appears in the JSON `incomplete` list.

## Related rules

[Test retries](test-no-retries.md) caps reruns after an initial failure.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/playwright-no-serial.md).

An `allowlist` entry can outlive the problem it excused. With
`reportUnusedAllowEntries: report`, a path or project that suppresses no
finding produces `unused-allow-entry` once its scope has been fully checked.
A matching file or project name alone does not justify keeping the exception.
