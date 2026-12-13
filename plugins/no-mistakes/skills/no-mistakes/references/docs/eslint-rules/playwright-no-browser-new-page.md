# `no-mistakes/playwright-no-browser-new-page`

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
