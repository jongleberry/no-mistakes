# `no-mistakes/playwright-test-timeout-cap`

## Why

Keep test and hook deadlines positive, finite and bounded. This opt-in ESLint/Oxlint
rule owns Playwright test deadlines; `playwright-assertion-timeout-cap` continues
to own assertion waits separately.

## Injected or wrapped test objects

Use `{ banOverrides: true, overrideTestNames: ["test", "fixture"] }` to check
identifiers by name even without a Playwright import. This reports
`test.setTimeout(60000)`, a saved `test.slow` reference and its call, and
`configure({ timeout: 60000 })` after `const { configure } = fixture.describe`.
A mode-only configuration passes. Names match in every scope, including
unrelated objects with the same name. List only names reserved for test objects.
The list defaults to empty and affects only the override ban.

## Disallowed

The rule checks admitted `test.setTimeout`, actual test/hook callback TestInfo
setters, `test.info()` setters, `describe.configure` timeout fields, recognized
configuration/project timeout fields and fixture tuple timeout options. It follows
immutable `const` aliases, renamed and nested destructuring (including statically
known computed `const` property keys), namespace imports, extended `test`
bindings, `registrationPackages` imports, bound setters with matching receivers,
and statically known computed names. Repeated
`require("@playwright/test")` loads of the same export are the same receiver. Partially applied setters
or slow methods and dynamic members on a proven framework API report as
unresolved under `unknownValues: "finding"`. Later call arguments do not
replace pre-bound arguments. [Unknown values](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/packages/eslint-plugin-no-mistakes/src/rules/playwright-test-timeout-cap.js#L28-L34) and [bound setters](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/packages/eslint-plugin-no-mistakes/src/rules/playwright-test-timeout-cap.js#L82-L106).

```ts
import { test } from '@playwright/test';
const { setTimeout: deadline } = test;
deadline(0);
test('too slow', async ({}, info) => {
  info.setTimeout(15000);
  info.slow(); // Effective45000 exceeds the default30000 cap.
});
```

## Allowed

The following describes locally legal operations, not full inherited-slot proof.

Positive finite values at or below the cap are accepted when `banOverrides` is
left off. Numeric arithmetic uses
an existing value evaluator, not execution or coercion. False slow conditions are
inert. A proven5000 slot becomes15000 after one slow call; repeated slow calls do
not multiply again. A later setter replaces the slot without resetting the SDK
slow latch. Ordinary fixture payload `{timeout:60000}` is not a fixture deadline;
only the SDK's fixture tuple options carry that budget.

```ts
import { test } from '@playwright/test';
test('bounded', async ({}, info) => {
  info.setTimeout(5000);
  info.slow();
  info.slow(); // Still15000.
});
```

These local setter/slow operations are legal. Under finding policy the test
registration still receives `effectiveSlot`: the preceding inherited deadline and
latch have not been proved by this callback. This is not a clean-file example or
an assertion that the legal slow operations exceed the cap.

## Related rules

- [`playwright-assertion-timeout-cap`](playwright-assertion-timeout-cap.md) owns assertion waits.
- [`vitest-timeout-cap`](vitest-timeout-cap.md) owns Vitest timeout carriers.

Callable timeout values remain unknown even when their return expression is a
known number. For example, `test.setTimeout(() => 1)` does not establish a
one-millisecond deadline, and a subsequent `test.slow()` retains an unknown
effective deadline. Numeric timeout values retain their normal cap checks.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-test-timeout-cap.md)
