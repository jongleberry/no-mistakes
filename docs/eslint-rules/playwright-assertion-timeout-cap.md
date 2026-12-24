# `no-mistakes/playwright-assertion-timeout-cap`

## Why

Large assertion-specific timeouts hide slow or flaky UI conditions. A bounded
timeout keeps tests focused on observable readiness.
The cap also covers class containment, accessible names, descriptions, error
messages, and ARIA snapshots. For example, `toHaveAccessibleName("Preview",
{ timeout: 20000 })` exceeds the default cap.

## Disallowed

```ts
// e2e/status.spec.ts
await expect(page.getByRole("status")).toHaveText("Done", { timeout: 30_000 });
```

```ts
// e2e/status.spec.ts
import { expect as check } from "@playwright/test";

let verify = check;
await verify(page.getByRole("status")).toHaveText("Done", { timeout: 30_000 });
```

```ts
// e2e/namespace.spec.ts
import * as playwright from "@playwright/test";

let pw = playwright;
await pw.expect(page.getByRole("status")).toBeVisible({ timeout: 30_000 });
```

```ts
// e2e/shorthand.spec.ts
import * as playwright from "@playwright/test";

let { expect } = playwright;
await expect(page.getByRole("status")).toBeVisible({ timeout: 30_000 });
```

## Allowed

```ts
// e2e/status.spec.ts
await expect(page.getByRole("status")).toHaveText("Done", { timeout: 5_000 });
```

```ts
// e2e/status.spec.ts
import { expect as check } from "@playwright/test";

let verify = check;
verify = custom;
await verify(page.getByRole("status")).toHaveText("Done", { timeout: 30_000 });
```

## Limits

A string or expression-free template key, optional chaining, one single-write `const`, `let`, or `var` alias, and `.call` or a literal-array `.apply` are the same static call when this file can see the binding. `pw.expect` counts only when `pw` is a namespace import from `@playwright/test`, `require("@playwright/test")`, `require("@playwright/test").expect`, `import pw = require("@playwright/test")`, or a single-write alias of that namespace. `import { "expect" as named }` counts too. A single-write `{ expect }` destructure of that namespace counts too, including `e.soft(loc)` and `pw.expect.soft(loc)`. `const slow = expect.configure(...)` and `const soft = expect.soft` count when that alias is a single write. `const check = makeExpect()` from another file reports `unanalyzable`. `const check = customAssertions.expect` is not that namespace. `const verify = check` still counts when `check` is a renamed `expect` import. TypeScript `as`, `satisfies`, `!`, angle-bracket assertions, instantiation expressions, and parentheses are transparent on the callee, the options object, the `timeout` key, and the number. A computed identifier key is not a static name.

A dynamic member `require("@playwright/test")[name]` admits the file, and a matcher that passes `timeout` reports `unanalyzable`. `"ignore"` stays quiet. A matcher written before that require is still checked. An import from another file is checked against the cap only when the exported name and the local name are both `expect`. Any other exported name reports `unanalyzable` when the matcher passes `timeout`. `import { expect as check } from "./fixtures"` stays quiet. An import from another package keeps the cap check when its local name is `expect`, and stays quiet when that local name is different.

```js
// assertions.mjs
export { expect as verify } from "@playwright/test";
```

```js
// e2e/status.spec.js
import { verify } from "../assertions.mjs";
// The imported alias is not known to be Playwright expect in this file.
verify(page.getByRole("status")).toBeVisible({ timeout: 30_000 }); // unanalyzable
```

The cap covers `expect.configure` too, but not the `configure` of another object, such as
`test.describe`. It does not cover `toPass`: that call retries a whole block and has no timeout
by default, so a written one is a bound worth keeping. The rule reads a number, a sum, difference,
product or quotient of numbers, and a `const` of the same file that holds one, so
`{ timeout: 60 * SECOND }` is checked. It does not judge a timeout imported from another
file, a `let`, or a value known only when the test runs.

## Related rules

This rule owns assertion-specific timeout caps.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-assertion-timeout-cap.md)
