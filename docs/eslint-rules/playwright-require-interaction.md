<!-- cspell:ignore dblclick -->

# `no-mistakes/playwright-require-interaction`

## Why

A Playwright test that navigates with `page.goto` but never acts on the page is
a page-load check. It stays green when the form, button, or menu it should
exercise is broken.

The test must also perform at least one user action, directly or through a
same-file helper the analyzer can follow. User actions are `click`,
`dblclick`, `fill`, `press`, `type`, `pressSequentially`, `selectOption`,
`check`, `uncheck`, `setInputFiles`, `dragTo`, `tap`, and any call on
`page.keyboard` or `page.mouse`, including when that device is passed to a
same-file helper. `hover`, `setChecked`, and `page.touchscreen` are not user
actions. A call whose options set `trial` to `true` does not count. A later
`trial` property replaces an earlier one, including one brought in by a spread.
A trial value that is not a static boolean, or an unresolved spread, does not
make the call trial-only.
A function passed as an argument counts only when the callee calls it, with
that call's arguments bound, including a callback the callee passes onward, or
when Playwright calls it through `test.step` or `expect.poll`. An immediately
invoked function counts. An omitted callback parameter uses its default when
the helper calls that default. A `const` alias of that callback counts when the
alias is called. A same-file `extend()` of `test` or `expect` still counts for
those callbacks.

Same-file `test.beforeEach` and `test.beforeAll` navigation counts as
navigation for every test in that scope, and a user action there satisfies the
rule. `test.afterEach` and `test.afterAll` do not. A tag on the test or an
enclosing `describe` opts out when it is one of the configured `allowTags`.

The rule follows same-file helpers, including aliases of `test`, `describe`,
`expect`, and the `page` fixture from `@playwright/test`. A same-named local
function that is not that import stays quiet. An imported helper whose body is
in another module stays quiet: if the test itself calls `page.goto` and the
only possible action is an imported call that receives the page, a locator, or
a keyboard or mouse, the rule does not report. If the test calls `page.goto`,
nothing acts, and nothing opaque runs, it reports.

## Disallowed

```ts
// e2e/home.spec.ts
import { expect, test } from "@playwright/test";

test("loads the home page", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});
```

```ts
// e2e/menu.spec.ts
import { test } from "@playwright/test";

test("hovers a menu", async ({ page }) => {
  await page.goto("/menu");
  await page.getByRole("button", { name: "Account" }).hover();
});
```

```ts
// e2e/checkbox.spec.ts
import { test } from "@playwright/test";

test("sets a checkbox", async ({ page }) => {
  await page.goto("/form");
  await page.getByRole("checkbox", { name: "Agree" }).setChecked(true);
});
```

```ts
// e2e/prepared.spec.ts
import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
});

test("loads the home page", async ({ page }) => {
  await expect(page).toHaveTitle("Home");
});
```

## Allowed

```ts
// e2e/save.spec.ts
import { test } from "@playwright/test";

test("saves", async ({ page }) => {
  await page.goto("/editor");
  await page.getByRole("button", { name: "Save" }).click();
});
```

```ts
// e2e/helper.spec.ts
import { test } from "@playwright/test";

async function save(page) {
  await page.getByRole("button", { name: "Save" }).click();
}

test("saves through a helper", async ({ page }) => {
  await page.goto("/editor");
  await save(page);
});
```

```ts
// e2e/smoke.spec.ts
import { expect, test } from "@playwright/test";

test("loads @smoke", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});

test("loads with the tag option", { tag: "@smoke" }, async ({ page }) => {
  await page.goto("/reports");
  await expect(page).toHaveTitle("Reports");
});
```

```ts
// e2e/group.spec.ts
import { expect, test } from "@playwright/test";

test.describe("smoke", { tag: "@smoke" }, () => {
  test("loads", async ({ page }) => {
    await page.goto("/");
    await expect(page).toHaveTitle("Home");
  });
});
```

```ts
// e2e/devices.spec.ts
import { test } from "@playwright/test";

test("types a query", async ({ page }) => {
  await page.goto("/search");
  await page.keyboard.type("query");
});

test("clicks the canvas", async ({ page }) => {
  await page.goto("/canvas");
  await page.mouse.click(10, 20);
});
```

```ts
// e2e/imported.spec.ts
import { test } from "@playwright/test";
import { openHome, save } from "./screen";

test("navigates in another module", async ({ page }) => {
  await openHome(page);
});

test("may act in another module", async ({ page }) => {
  await page.goto("/editor");
  await save(page);
});
```

```ts
// e2e/hook.spec.ts
import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/docs");
  await page.getByRole("link", { name: "Docs" }).click();
});

test("opens the docs", async ({ page }) => {
  await expect(page).toHaveTitle("Docs");
});
```

```ts
// e2e/local-test.spec.ts
function test(title, body) {
  return body({ page: title });
}

test("not a Playwright test", async ({ page }) => {
  await page.goto("/");
});
```

## Options

The rule is opt-in. It is not included in `configs.recommended` or
`configs.strict`.

`allowTags` defaults to `["@smoke"]`. A test or enclosing `describe` opts out
when its Playwright `tag` option (a string or an array of strings) or a
whitespace-delimited `@tag` token in its title exactly equals one of those
strings. A `const` binding of that options object, or of the tag string or
array, is followed, including a spread of that array. A `let` or `var` binding
is not. In one options object,
a later `tag` property replaces an earlier one, including through a resolved
object spread. Spreading the same const options object more than once still
uses that object's tag. An unresolved spread drops that object's tag, so a stale
earlier value does not opt the test out. A configured list replaces the
default; it does not append. An empty list disables tag opt-out.

```js
{
  files: ["e2e/**/*.spec.ts"],
  rules: {
    "no-mistakes/playwright-require-interaction": [
      "error",
      { allowTags: ["@smoke"] },
    ],
  },
}
```

```js
{
  files: ["e2e/**/*.spec.ts"],
  rules: {
    "no-mistakes/playwright-require-interaction": [
      "error",
      { allowTags: ["@audit"] },
    ],
  },
}
```

With that second configuration, `@audit` opts out and `@smoke` does not.

## Fix

Perform a user action on the destination, or tag an intentional page-load
check:

```ts
import { test } from "@playwright/test";

test("saves", async ({ page }) => {
  await page.goto("/editor");
  await page.getByLabel("Name").fill("Ada");
  await page.getByRole("button", { name: "Save" }).click();
});
```

## Suppression

```ts
import { expect, test } from "@playwright/test";

// no-mistakes-disable-next-line playwright-require-interaction -- this spec only checks the page load
test("loads the home page", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});
```

Qualified `no-mistakes/playwright-require-interaction` directives and
`no-mistakes-disable-line` / `no-mistakes-disable-file` are also accepted.

## Related rules

- [`playwright-assert-after-navigation`](playwright-assert-after-navigation.md)
  requires an awaited web-first assertion after each navigation.
- [`playwright-no-empty`](playwright-no-empty.md) rejects empty test ids.
