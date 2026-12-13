# `no-mistakes/playwright-assertion-timeout-cap`

## Options

- `max` is the largest permitted assertion timeout in milliseconds. It defaults
  to `10000`.
- `unanalyzable` is `finding` or `ignore`. It defaults to `finding`. A dynamic
  `require`, a computed destructure of `@playwright/test`, or an import from
  another file whose exported name is not `expect` reports `unanalyzable` when
  that matcher passes a `timeout` property. `import { expect } from "./fixtures"`
  keeps the cap check, because the exported name and the local name are both
  `expect`. `const { expect } = require("./fixtures")` keeps that same cap check.
  `const check = expect` after `import { expect } from "./fixtures"` keeps it too.
  `import { expect as check } from "./fixtures"` stays quiet.
  `import { test as expect } from "./fixtures"` reports `unanalyzable`. A
  renamed import from another package, such as
  `import { expect as check } from "chai"`, stays quiet. An import whose local
  name is `expect` keeps the cap check for
  any package, including `@playwright/experimental-ct-react`. Reassigned `let`
  bindings stay quiet. A matcher with no `timeout` property stays quiet.

## Fix

Wait for a specific UI condition, improve the setup, or adjust the test's
overall budget rather than increasing one assertion beyond the cap.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/playwright-assertion-timeout-cap -- third-party report has a documented 20s SLA
// no-mistakes-disable-next-line playwright-assertion-timeout-cap -- third-party report has a documented 20s SLA
// no-mistakes-disable-line playwright-assertion-timeout-cap -- third-party report has a documented 20s SLA
// no-mistakes-disable-file playwright-assertion-timeout-cap -- third-party report has a documented 20s SLA
await expect(report).toBeVisible({ timeout: 20_000 });
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
