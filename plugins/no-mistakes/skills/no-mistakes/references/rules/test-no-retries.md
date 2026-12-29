<!-- cspell:ignore Wandalen wretry pushd -->

# `test-no-retries`

Run `no-mistakes check --root <root> --format json` with this rule enabled.

For a Playwright conditional `retries` list, keep each `count` at or below
`maxRetries`. The largest known count sets the bound when all entries are
readable. A dynamic count can still produce an unverified finding.

Check Bun `test.retry` defaults and per-test retry options, Vitest `test.retry` and suite or test `retry` options, Playwright
`retries` and `test.describe.configure()`, Jest `jest.retryTimes()`, GitHub
Actions retry steps, and opt-in `include`-matched `.config/nextest.toml` /
`*.nextest.toml` and NUnit `[Retry(N)]` C# files. The rule reports counts
above the cap and settings whose count it cannot determine.

## NUnit

NUnit counts the first attempt in `[Retry(N)]`. With the default cap of zero
retries, `[Retry(3)]` exceeds the cap by two and `[Retry(1)]` runs once.
`[Retry(0)]` can prevent the test from running. Remove the attribute to
run the test once and keep failures visible.

## Bun

Bun tests can enable retries in the last argument, for example
`test.serial("load", load, { retry: 2 })`. The same check applies to
`test.concurrent`, `test.if`, `test.skipIf`, `test.todoIf` and `test.each`.
An explicit zero overrides the default. Without a retry override, runnable
tests inherit the applicable `[test]` retry setting.

For Bun, check every `bunfig.toml` from each test file's directory through
the repository root. Bun reads only the file in the directory where `bun test`
starts; the source does not say where that is, so each file over the cap is
reported once with the invocation directory that makes it apply. A `test` or
`it` imported from `bun:test` inherits the `[test]` table’s `retry` unless the
call proves that its options set `retry`, including zero. Numeric timeouts do
not override it, including arithmetic such as `10 * 1000`. If a positional
timeout is unreadable, use a numeric literal or `{ timeout: value }`. Pass
the callback and options separately instead of spreading the argument list.
Keep the final explicit count within the cap even on `test.skip`, including
when a constant or spread supplies the count. Runnable forms include `each`, `if`, `skipIf`, `todoIf`,
`serial`, `concurrent`, `only`, `failing` and chains; `skip` and `todo` do not
run and do not inherit. An unreadable options value, spread, or computed key
follows `options.unanalyzable` when an applicable `bunfig.toml` is over the
cap or unreadable. A missing setting defaults to zero. Malformed TOML and
nonnumeric counts also follow `options.unanalyzable`. The check models file
settings, so it cannot see a `bun test --retry` command-line override.

## Configuration

```yaml
rules:
  - rule: test-no-retries
    scope: repository
    options:
      files: [config/browser-options.ts]
      testCommands:
        - [pnpm, test:unit]
      allowlist:
        - path: tests/remote-grid/**
          reason: External test grid can temporarily reject a browser session
```

## Options and defaults

| Option | Default | Meaning |
| --- | --- | --- |
| `maxRetries` | `0` | Nonnegative integer cap on additional attempts. |
| `testCommands` | `[]` | Literal argument prefixes that identify test commands in workflow scripts. For `[pnpm, test:unit]`, `pnpm test:unit -- --changed` matches. An empty list disables shell loop matching. |
| `files` | `[]` | Repository-relative globs for Playwright and Vitest config modules in the rule's scope. The rule checks readable Playwright factory returns even without an import. It checks Vitest entries only when a config directly imports that export. Both checks cover conditional branches and inline projects. |
| `unanalyzable` | `report` | What to do with a part of a runner config that the rule cannot read. `report` and `error` fail the check, `advise` lists it without failing, `ignore` drops it. |
| `fixtures` | `[]` | Repository-relative `{ module, export }` entries treated as Playwright's `test` when a local fixture module wraps `test` in a helper the static analysis cannot follow. |
| `allowlist` | `[]` | Exceptions with exactly one of `path` (repository-relative glob) and `project` (literal runner project name). Each entry requires a nonempty `reason`. Use a path for a test file, workflow, or whole config. |

The rule checks recognized actions even when `testCommands` is empty. Both
`max_attempts` for `nick-fields/retry` and `attempt_limit` for
`Wandalen/wretry.action` count the initial run. With `maxRetries: 1`, a limit of
two attempts is within the cap. When omitted, the actions default to three
and two attempts respectively. [nick-fields/retry inputs](https://github.com/nick-fields/retry/blob/master/action.yml),
[Wandalen/wretry.action inputs](https://github.com/Wandalen/wretry.action/blob/master/action.yml).

For a `for` loop over a literal list, the rule subtracts the initial run from
the number of iterations. An unverified loop bound produces a finding. A `for`
loop or `while`/`until read` loop that expands its iteration variable in
the test command—or in a command piped into it, or a directory change
(`cd`/`pushd`) or `export` before it—can run different test inputs, unless the
test command is followed by retry control flow (`&& break`, `|| continue`,
`if <test>; then break`, or their negated forms). A loop that only logs its
iteration variable, updates `cd` or `export` only after the test command, or
leaves its iteration variable unused still counts as a retry.

## Effort

The rule runs at `max`. If you request `low`, the check warns that only
`max` is available and runs at that level.

## Valid example

```ts
// vitest.config.ts
import { defineConfig } from "vitest/config";

export default defineConfig({ test: { retry: 0 } });
```

## Counterexample

```ts
// checkout.test.ts
import { describe, test } from "vitest";

describe("checkout", { retry: 2 }, () => {
  test("shows the receipt", { retry: 1 }, checkReceipt);
});
```

## Fix

Remove the retry and reproduce the first failure. Wait for the condition the
test asserts, or isolate shared state that another test can change.

## Suppression

Use a reasoned `allowlist` entry for an intentional exception. To suppress a
single occurrence, use `no-mistakes-disable-line test-no-retries` or
`no-mistakes-disable-next-line test-no-retries` at the finding. To suppress a
file, add `no-mistakes-disable-file test-no-retries`. Use `#` in YAML and TOML
and `//` in TypeScript or JavaScript.

## Limits

The rule reads what a reader sees at once: configuration objects exported
directly or via a local `const`, every argument of `defineConfig` and Vitest's
`mergeConfig`, every `return` of a Vitest configuration callback, and a call of a
function in the same file that takes no parameters and is one `return`. ES imports
and `require` both work. `defineConfig` may come
from `vitest/config`, `vite`, `vite-plus`, `@playwright/test`, `playwright/test`,
`@playwright/experimental-ct-*` or `next/experimental/testmode/playwright`. The
same holds for the config functions of `@nuxt/test-utils/config`,
`@cloudflare/vitest-pool-workers/config` and `astro/config`. It also reads a
spread of an object it can read, such as `...(process.env.CI ? { retry: 2 } : {})` or
`...(ci && { retry: 2 })`. As in the
runner, a later argument wins, so a later `retries: 0` clears an earlier count,
and Playwright projects with the same name are one project. For `projects`, the
rule also follows a named or default import, including through static
re-exports, to an unchanged `const` array in a module of the repository, and
reports retries or unreadable entries at their lines in that module.
The rule also follows imported project objects in the list. For example,
an imported project with `test: { retry: 0 }` passes, while `retry: 2` is
reported at its definition under the default limit.

The root config and an imported project list both follow unchanged constants
in their own file. If `one` is a local object, `...one.test` can include another
spread such as `...budget`. The rule reports a retry at the property that sets
it. Vitest's `retry: { count: 2 }` and `retry: process.env.CI ? 2 : undefined`
both specify two retries on a reachable path. A branch above the limit still
produces a finding when another branch is unreadable. An explicit value such
as `retry: process.env.RETRY` still produces an unverified count. So does
`Number({ count: 0, valueOf: () => 2 })`, because numeric conversion can
ignore the object's `count`. A later spread or computed key can replace a
count, so the rule does not claim that number is proven. This also applies
to Vitest test options and Playwright config and configure calls.
Bun follows unchanged local options. An opaque options variable or an
unreadable retry count in that variable follows the `unanalyzable` policy.
A write to a different setting leaves the count intact when the rule can
identify which property changed.

In `retry: process.env.CI ? (isSlow() ? 2 : 0) : 0`, only the nested call
can select two retries. The rule cannot compare that condition safely, so
`options.unanalyzable` decides how to report it. This also applies when a
constant, object member or spread supplies that branch. A short circuit
such as `false && 2` never selects two retries.

In `retry: process.env.CI ? process.env.RETRY : (isSlow() ? 2 : 0)`,
the nested condition takes precedence over the unreadable explicit count
when two exceeds the limit. The rule reports the condition through
`options.unanalyzable`.

A later Playwright layer may override an imported project by name. Counts at
or below `maxRetries` in the import stay clean. If a higher count may be
overridden, put the final count directly in the exported project to make
the result verifiable.

An exported config wrapped
in an imported function that only returns its single parameter is judged by
the argument. A wrapper that changes the config or has multiple returns stays
unanalyzable.

A conditional between two configs, two `test` blocks, two `projects` lists or
two spread objects, and each `return` of a callback, is a choice.
The rule judges every configuration that the choices combine to, and reports a
retry that applies in at least one of them. Set `retry: 0` in every branch, or
in a later argument, to clear it. Conditions with the same text count as one
condition, so the rule never combines opposite branches of them. When such a
condition can change between two reads, as in `flag() ? ... : ...` written
twice, a clean result does not cover that case: read it once into a `const`.
Nested conditionals carry each branch's condition into inner branches; when a
nested condition cannot be compared safely (such as a call expression or
reassigned binding), the rule reports it through `options.unanalyzable`
(`report`, `advise`, or `ignore`) instead of as an ordinary finding.
When the choices combine to more than 64 configurations, the rule reports a
count above the cap as an unverified retry count if a choice may replace it: use
fewer conditions, or put the count in the last argument. A count that no choice
may replace is still reported as it is. The rule also reports a recognized retry setting whose count it cannot verify.

## Parts that cannot be read

A retry count can also hide in a part that the config file does not show. The
rule reports that part with the target `unanalyzable`, unless something later in
the config sets the count:

| Form | Example |
| --- | --- |
| Imported or built config | `export default makeConfig()`, `mergeConfig(shared, ...)` |
| Callback that returns one | `defineConfig(() => shared)` |
| Config passed to an imported wrapper | `withDefaults({ ... })`, also from a package that is not named above |
| `test` block or package/changed `projects` | `{ test: testOptions }`, `projects: [...packageProjects]` |
| Computed project path | `projects: [path.resolve(__dirname, "apps/web")]`, `` projects: [`${root}/apps/web`] `` |
| Computed key | `{ test: { [key]: 2 } }` |
| No default export | `export const config = { ... }` |
| Function of the file with parameters, or with more than one `return` | `suite("orders", 2)`, `...overrides()` |
| List built by a method | `browsers.map(...)`, `desktop.concat(phones)`, `projects.filter(Boolean)` |
| Member of an object returned by an unknown factory | `{ test: makeProject().test }` |
| Variable that is not a `const` | `let test = { retry: 0 }` |
| `const` or imported object or list that a module changes | `config.workers = 4`, `projects.push(...)`, `Object.assign(base, ...)` |
| Later or partial write to `module.exports` | `module.exports.retries = 2`, `Object.assign(module.exports, ...)` |
| Unreadable `test.describe.configure(...)` argument | `test.describe.configure(importedOptions)`, `test.describe.configure(...args)` |

A literal string in `projects` is quiet: it names another config file. A count
that stands beside an unread part is still reported. `test.describe.configure(...)`
reads object literals, spreads, conditionals, and local `const`s (including
`const` retry counts). The rule does not see a
change that another function or a second name makes, as in `tune(config)`.

To fix one, do the first that applies:

1. Set the count after the unread part: `mergeConfig(shared, defineConfig({ test:
   { retry: 0 } }))` or `{ ...shared, retries: 0 }`. This does not cover projects
   that the unread part adds, and it cannot clear an unread entry of a
   `projects` list, because each project may set its own count.
2. Write the settings, or the projects, in the config file as object literals.
   A `projects` list may also be a plain unchanged `const` array exported from
   a module of the repository.
3. For a Playwright or Vitest factory, name its module in `options.files`.
4. For a config that another config extends, list the base in
   `tests.vitest.configs` or `tests.playwright.configs`. The rule then judges its
   default export there as a whole config, and stays quiet where `base`,
   `base.test` or `base.projects` is used in the same place. Another member, such
   as `base.ci`, stays unread. So does a module of test options that is used as
   the `test` block: as a whole config, its `retry` means nothing.
   The list replaces the default discovery, so name every runner config in it as
   well as the base: a config that is left out is no longer checked. The lists
   are shared `tests` settings, so other features use them too.
5. Accept it with an `allowlist` entry, a disable comment, or
   `unanalyzable: advise`.

When an unread config may add projects, the rule reports only the config itself,
not each project. An `allowlist` entry is not reported as unused while a file
has an unread part.

Set `options.files` for modules that export or return Playwright or Vitest configs,
such as `config/browser-options.ts` when the config calls
`defineConfig(createBrowserOptions())`. Findings point to the returned
`retries` or `test.retry` property. When the config directly imports a named
or default value or calls an imported factory, an unreadable result goes
through `options.unanalyzable` at the export or return. Suppress it there.
For `return build({ retries: 2 })`, the argument counts only if the rule can
prove the wrapper forwards it. Return a literal config or set the count
after the call. Unused opaque helpers stay quiet. Configuration assembled at runtime and reruns inside
external scripts need review. For custom config names, set
`tests.vitest.configs` and `tests.playwright.configs`. Test calls are checked
in `.test` and `.spec` files and under `__tests__`. Use `include` for a
different layout. When set, `tests.playwright.testInclude` selects the files
for Playwright calls. `tests.playwright.testExclude` excludes Playwright calls
while Vitest and Jest calls keep their own scope. Playwright calls can use local imports, re-exports, static `test.extend()`
chains, repository-local wrapper functions that return their argument or its
`.extend(...)` result, and repository-local factory functions that return
Playwright's `test` or its `.extend(...)` result. When a spec calls `<binding>.describe.configure(...)`
on an imported binding that cannot be resolved to Playwright's `test` (such as
an opaque wrapper, an ambiguous or cyclic export, or an unrelated imported
object with a `.describe.configure` method), retry settings above the cap or
with an unknown count produce an `incomplete` entry naming the file, line,
and binding. Add the export to `options.fixtures` if it is a Playwright fixture, or exclude/suppress
the file if it is not. When provenance survives through a receiver that cannot
be fully traced, such as a later assignment, a mutable or destructured fixture
export, or an untraceable factory argument or return, the rule records
`incomplete` even when the retry count is within the configured cap. A
configured fixture establishes the identity of its imported export. Local
choices, later assignments, and wrappers applied at the call site still need
to preserve that identity. The rule reports a malformed fixture module at
the importing spec, including through re-exports, wrappers, and entries in
`options.fixtures`. See [Playwright receiver limits](playwright-no-serial.md#limits).
Bind the rule application to a Vitest project with
`rules[].tests.vitest` to check global Vitest calls. Workflow discovery uses
`ci.workflowDirs`. An unreadable or malformed input also appears in the JSON
`incomplete` list.

## Related rules

[Playwright serial execution](playwright-no-serial.md) checks settings that
hide failures caused by concurrent test execution.

## Stale exceptions

Set `reportUnusedAllowEntries: report` to fail on an `allowlist` entry
that suppresses no finding. Remove the reported entry. Each matching
exception gets credit, including overlapping paths and projects. A path
glob needs at least one eligible file and complete checks of all matches.
Project entries need complete coverage of the rule’s inputs. Partial
coverage or a parse failure in that scope leaves the entry unreported. A
literal path is also reported when a run over the whole repository proves that
its file was deleted.
