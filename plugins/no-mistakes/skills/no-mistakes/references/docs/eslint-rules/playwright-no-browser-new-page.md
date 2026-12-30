# `no-mistakes/playwright-no-browser-new-page`

## Why

Calling `browser.newPage()` inside a Playwright spec opens a new, unmanaged
browser context and page that bypass the suite's shared page fixture. Auth
state, base URLs, console and page-error listeners, tracing hooks, custom
routes, and automatic teardown registered by the shared fixture are skipped,
and unclosed pages can leak across workers.

Specs should receive the configured shared page fixture (for example `page` or
a project-specific fixture such as `appPage`) instead of calling
`browser.newPage()`. When a spec legitimately needs a second isolated session,
create an explicit context with `browser.newContext()` and close it in the test
or a fixture.

## Disallowed

```ts
// e2e/orders.spec.ts
import { test } from "@playwright/test";

test("loads orders", async ({ browser }) => {
  const page = await browser.newPage();
  await page.goto("/orders");
});
```

```ts
// e2e/orders-alias.spec.ts
import { test } from "@playwright/test";

test("opens page through alias", async ({ browser: localBrowser }) => {
  const { newPage } = localBrowser;
  await newPage();
});
```

```ts
// e2e/orders-dynamic.spec.ts
import { test } from "@playwright/test";

declare const method: string;

test("dynamic browser access is unanalyzable", async ({ browser }) => {
  await browser[method]();
});
```

```ts
// e2e/orders-import-equals.spec.ts
import test = require("@playwright/test");

test("loads orders", async ({ browser }) => {
  await browser.newPage();
});
```

```ts
// e2e/orders-reexport.spec.ts
import { test } from "@example/e2e-fixtures";

test("loads orders", async ({ browser }) => {
  await browser.newPage();
});
```

```ts
// e2e/orders-helper.spec.ts
import { test, type Browser } from "@playwright/test";

async function openRawPage(browser: Browser) {
  return browser.newPage();
}

test("opens page through helper", async ({ browser }) => {
  await openRawPage(browser); // reports, naming `openRawPage`
});
```

## Allowed

```ts
// e2e/orders.spec.ts
import { test } from "./fixtures";

test("loads orders", async ({ appPage }) => {
  await appPage.goto("/orders");
});
```

```ts
// e2e/orders-monitored.spec.ts
import { test, type Browser, type Page, type TestInfo } from "@playwright/test";

async function withMonitoredPage(
  browser: Browser,
  _testInfo: TestInfo,
  fn: (page: Page) => Promise<void>,
) {
  const context = await browser.newContext();
  try {
    const page = await context.newPage();
    await fn(page);
  } finally {
    await context.close();
  }
}

test("shares monitored context helper", async ({ browser }, testInfo) => {
  await withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
});
```

```ts
// e2e/orders-imported-helper.spec.ts
import { test } from "@playwright/test";
import { withMonitoredPage } from "./helpers/monitored-page";

test("passes browser to an imported helper", async ({ browser }, testInfo) => {
  await withMonitoredPage(browser, testInfo, async (page) => {
    await page.goto("/orders");
  });
});
```

```ts
// e2e/orders-reexport-page.spec.ts
import { test } from "@example/e2e-fixtures";

test("loads orders", async ({ page }) => {
  await page.goto("/orders");
});
```

```ts
// e2e/isolated-context.spec.ts
import { test } from "@playwright/test";

test("opens an isolated browser context", async ({ browser }) => {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto("https://example.test/public");
  await context.close();
});
```

```ts
// e2e/fixture-definition.ts
import { test as base } from "@playwright/test";

export const test = base.extend({
  appPage: async ({ browser }, use) => {
    const page = await browser.newPage();
    try {
      await use(page);
    } finally {
      await page.close();
    }
  },
});
```

## Options

The rule is opt-in and is not included in `configs.recommended` or
`configs.strict`.

```js
{
  files: ["e2e/**/*.spec.ts"],
  rules: {
    "no-mistakes/playwright-no-browser-new-page": [
      "error",
      {
        fixtureName: "appPage",
        registrationPackages: ["./fixtures"],
      },
    ],
  },
}
```

- `fixtureName` names the shared page fixture recommended in diagnostics. It
  defaults to `"page"` and must be a non-empty string.
- `browserFixtureName` names the Playwright browser fixture property inspected
  on admitted test and hook callbacks. It defaults to `"browser"` and must be a
  non-empty string.
- `registrationPackages` lists additional module specifiers (beyond
  `"@playwright/test"`) whose `test` and `mergeTests` exports are admitted
  Playwright registrars. It defaults to `[]`.
- `unanalyzable` controls undecidable shapes involving Playwright fixtures, the
  browser binding, or test callbacks. It defaults to `"finding"` so uncertain
  inputs are surfaced rather than silently passing; set `"ignore"` to report
  only definite `browser.newPage()` references.
- `message` replaces the diagnostic text for definite `browser.newPage()`
  findings.

## Fix

Receive the configured shared page fixture in the test callback instead of
calling `browser.newPage()`:

```ts
import { test } from "./fixtures";

test("loads orders", async ({ appPage }) => {
  await appPage.goto("/orders");
});
```

If the test intentionally needs a separate browser context, call
`browser.newContext()` and close it when done.

## Limits

This rule is single-file and analyzes admitted Playwright test and hook
registrations (`test`, `only`, `skip`, `fixme`, `fail`, `beforeEach`,
`beforeAll`, `afterEach`, `afterAll`, `test.extend(...)`, and `mergeTests(...)`)
from `"@playwright/test"` and configured `registrationPackages` (ESM imports
and CommonJS `require`). When a test registration cannot be traced to a
recognized test package, a numeric final argument in a three-argument call is
treated as a Vitest/Jest timeout, so the middle argument remains the callback.
A registration traced to `@playwright/test` still uses the final argument as
its callback. Fixture factory definitions inside `test.extend({ ... })` are
intentionally out of scope so projects can define their shared page fixture.

When a test or hook passes `browser` as a positional argument to a helper
function, the rule follows that argument into same-file helpers (including
transitive and recursive chains, bounded by analysis depth and step budget). A
same-file helper stays quiet when every reachable use of its browser parameter
avoids `browser.newPage()` (for example, opening and closing an isolated
`browser.newContext()`). If the helper or a same-file helper it forwards
`browser` to calls `browser.newPage()`, the call site is reported and names the
helper chain.

When `browser` is passed to a helper imported from another module (named
import, default import, static namespace member, a `const` binding or
destructuring from `require("./helpers")`, or a local `const` alias to one), this rule stays quiet rather than reading other modules or reporting
`unanalyzable`; cross-file checks belong to `no-mistakes check`.

When `unanalyzable` is `"finding"` (the default), unresolved non-imported or
dynamic helpers, reassigned helper bindings, callback parameters, same-file
helpers that exceed the analysis depth or step budget or inspect `browser`
through rest parameters, `arguments`, `eval`, dynamic member access
(`browser[method]()`), dynamic or rest destructuring, reassigned bindings,
escaping `browser` or raw `fixtures` references, spread registration or helper
arguments, partially bound callbacks, unresolved external callbacks, and
dynamic registrar properties are reported instead of silently passing.

`import test = require("@playwright/test")` and a value import of the name
`test` from any other module are not traced to a Playwright registrar. A direct
`test(...)` call reports `unanalyzable` on the call when the visible callback
uses `browser.newPage()` (directly or through a same-file helper), when that
callback cannot be proved free of it (rest or dynamic fixture bindings, an
unresolved callback or non-imported helper), and stays quiet when the visible
callback, any same-file helpers it calls, or imported helpers it passes
`browser` to do not produce a local finding. A direct
`import { test } from "@playwright/test"` still reports the definite
`browser.newPage()` finding. `test.only` and hook calls on an untraceable
binding are outside this check.

## Suppression

```ts
// no-mistakes-disable-file playwright-no-browser-new-page -- verifies raw browser.newPage behavior
import { test } from "@playwright/test";

test("dedicated browser.newPage contract", async ({ browser }) => {
  // no-mistakes-disable-next-line playwright-no-browser-new-page -- verifies raw browser.newPage behavior
  const page = await browser.newPage(); // no-mistakes-disable-line playwright-no-browser-new-page -- verifies raw browser.newPage behavior
  await page.close();
});
```

Qualified `no-mistakes/playwright-no-browser-new-page` directives and standard
ESLint suppression comments are also accepted.

## Related rules

- [`playwright-no-hoisted-unique-token`](playwright-no-hoisted-unique-token.md)
  keeps per-worker fixture tokens inside hooks.
- [`playwright-test-timeout-cap`](playwright-test-timeout-cap.md) caps or bans
  per-test deadline overrides.
- [`forbidden-member-chains`](forbidden-member-chains.md) bans static member
  chains lexically without Playwright fixture provenance.
