<!-- cspell:ignore Wandalen wretry -->

# `test-no-retries`

Reports explicit test retries above a configured cap and retry settings whose
count cannot be determined. Retries can hide the first failing result and let
timing or shared-state bugs persist.

## Playwright conditional retries

With a cap of one, `retries: [{ count: 1, condition: /timeout/ }]` passes.
A second entry with `count: 3` exceeds the cap even if its condition rarely
matches. An unknown count still needs verification. This includes lists and
entries that may have changed since their declaration.

## NUnit

NUnit counts the first attempt in `[Retry(N)]`. With the default cap of zero
retries, `[Retry(3)]` exceeds the cap by two and `[Retry(1)]` runs once.
`[Retry(0)]` can prevent the test from running. Remove the attribute to
run the test once and keep failures visible.

## Bun

A test imported through a barrel that uses `export *` still follows the
retry limit when the export resolves to `test` or `it` from `bun:test`.

Bun tests can enable retries in the last argument, for example
`test.serial("load", load, { retry: 2 })`. The same check applies to
`test.concurrent`, `test.if`, `test.skipIf`, `test.todoIf` and `test.each`.
An explicit zero overrides the default. Without a retry override, runnable
tests inherit the applicable `[test]` retry setting.

With a cap of one, a package that sets `retry = 2` under `[test]` in
`bunfig.toml` gets one finding at the setting when a Bun test inherits it.
Bun reads only the `bunfig.toml` in the directory where `bun test` starts.
Because the source does not say where the command starts, the rule checks
every `bunfig.toml` from the test file's directory through the repository
root. It reports each one over the cap once, and the message names the
directory whose invocation makes it apply. A harmless nested file therefore
does not hide a root file over the cap.

A numeric timeout such as `10 * 1000` inherits the default. If a positional
value is hard to classify, use a numeric literal or `{ timeout: value }`.
A spread such as `test("x", ...args)` can supply its own retry options.
The cap applies to explicit counts even on `test.skip`, including counts
from an unchanged constant or object spread. The last setting wins.

An explicit `retry`, including `{ retry: 0 }`, stops inheritance. When an options
value cannot be read, or a spread or computed key may add `retry`, the rule
reports the registration through `unanalyzable` only when an applicable
`bunfig.toml` is over the cap or unreadable. A Vitest test in the same
package cannot activate a Bun default.

## Why and when

A suite that passes on its second attempt can look healthy in CI even when
tests share state or race each other. A retry cap makes those extra attempts
visible in review.

## What it catches

| Runner | Settings and calls |
| --- | --- |
| Bun | Each `bunfig.toml` from the test's directory through the repository root can supply `test.retry` when `bun test` starts in that file's directory. Runnable `test` and `it` registrations without their own proven `retry` inherit it, including `each`, `if`, `skipIf`, `todoIf`, `serial`, `concurrent`, `only`, `failing` and chains; `skip` and `todo` do not run. A numeric timeout argument is not an override. |
| Vitest | `test.retry` in configuration, including `mergeConfig` layers, configuration callbacks and inline project configuration, and `retry` in the options of `test`, `it`, `describe` and `suite`, also through `each`, `for`, `skipIf`, `runIf` and `extend`. |
| Playwright | `retries` in configuration, inline projects, selected config factories, and `test.describe.configure()` calls on Playwright's `test` or local fixtures extended from it. |
| Jest | `jest.retryTimes()`. |
| GitHub Actions | The `nick-fields/retry` and `Wandalen/wretry.action` actions, and Bash or `sh` rerun loops containing a configured test command. |
| cargo-nextest (opt-in) | `retries` in `.config/nextest.toml` / `*.nextest.toml` profiles and overrides when matched by `include`. |
| NUnit / C# (opt-in) | `[Retry(N)]` resolved to `NUnit.Framework.Retry` via `tree-sitter-c-sharp` when matched by `include`. |

A retry repeats the same test input. A workflow loop that runs the suite
once per browser can cover different inputs. A loop that runs the same
command until it passes can hide a failure.

## Valid example

With retries disabled, the first failure fails the run.

```ts
// vitest.config.ts
import { defineConfig } from "vitest/config";

export default defineConfig({ test: { retry: 0 } });
```

## Counterexample

Both the suite and the individual test allow another attempt. With a
zero-retry cap, the rule reports both settings.

```ts
// checkout.test.ts
import { describe, test } from "vitest";

describe("checkout", { retry: 2 }, () => {
  test("shows the receipt", { retry: 1 }, checkReceipt);
});
```

## Limits

The rule checks static settings and calls. It reports a recognized retry
setting with an unknown count. A part of a runner config that its file does not
show, such as `export default makeConfig()` or `{ test: testOptions }`, a later
or partial write to `module.exports` (such as `module.exports.retries = 2` or
`Object.assign(module.exports, ...)`), or an unreadable argument to Playwright's
`test.describe.configure(...)` (such as an imported object, a mutated `const`,
or a spread argument), may set retries out of sight. A clean result would then
claim more than the rule knows, so it reports that part as `unanalyzable` until
the config or call sets the count itself.
`test.describe.configure(...)` reads object literals, spreads, conditionals,
and local `const`s (including `const` retry counts).
The `unanalyzable` option decides what such a part does: `advise` lists it
without failing the check. The rule reads only what a reader sees at once, such as
an object literal, a `const` or a spread of one, as the
[forms that are read](../../test-cases/rules/test-no-retries/fixture/written-out)
show. It does not work out what a helper with parameters or a `map` returns: a
wrong guess would let a retry count pass as clean.
The [saved example](../../test-cases/rules/test-no-retries/fixture/unread) shows
each form next to one that is clean. For `projects`, the rule also follows a
named or default import through static re-exports to an unchanged `const` array
in a module of the repository, as the
[imported project list cases](../../test-cases/rules/test-no-retries/fixture/imported-projects)
show. The rule also follows imported project objects in the list. For example,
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

In Playwright, a later layer can replace the retry count of a project with the
same name. An imported list with counts within the limit stays clean. If a
later layer could replace an excessive count, the rule reports the merge as
unanalyzable because it cannot prove which count applies.

When a Playwright or Vitest config takes a whole config from a module listed
in `files`, the rule can point to the export or return that hides the count.
For example, `return build({ retries: 2 })` does not prove two retries.
An external builder could discard its argument. The rule reports the
unreadable call once in the module and still checks readable branches.
Unused opaque helpers in the same module stay quiet.

An exported config wrapped
in an imported function that only returns its single parameter is judged by
the argument. A wrapper that changes the config or has multiple returns stays
unanalyzable. If it cannot establish whether a receiver
is a Playwright test, the report can mark the analysis incomplete.
Reruns inside external scripts can escape detection.

A config that chooses between settings, such as retries in CI and none locally,
is judged once for each branch. Retries in one branch hide a flaky test there,
so another branch without them does not excuse the config. Conditions with the
same text count as one condition, so a condition that changes between two reads
is not covered. Nested conditionals carry each branch's condition into inner
branches, and a nested condition that cannot be compared safely (such as a call
expression or reassigned binding) is reported through `options.unanalyzable`
instead of as an ordinary finding. The
[saved example](../../test-cases/rules/test-no-retries/fixture/choices) shows
the forms.

A settings file that cannot be read as UTF-8 also marks the analysis
incomplete, because its retries are unknown. A file-level disable comment still
counts there, so one Latin-1 byte does not undo an exception already accepted.

## Related rules

[Playwright serial execution](playwright-no-serial.md) checks settings that
hide failures caused by concurrent test execution.

An `allowlist` entry can outlive the problem it excused. With
`reportUnusedAllowEntries: report`, a path or project that suppresses no
finding produces `unused-allow-entry` once its scope has been fully checked.
A matching file or project name alone does not justify keeping the exception.
