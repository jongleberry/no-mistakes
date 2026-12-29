# `playwright-no-meta-chord`

## Why

A shortcut that uses Command on macOS often uses Control on Linux and Windows.
A test that sends Meta everywhere can miss the action on CI even when the
application handles the native shortcut correctly.

## Disallowed

```ts
import { test } from "@playwright/test";

test("duplicate a tile", async ({ page }) => {
  await page.keyboard.press("Meta+D");
  const { keyboard: keys } = page;
  await (editing ? keys : page.locator("input")).press("Meta+A");
  await page.getByLabel("Palette").press("Alt+Meta+D", { delay: 25 });
});
```

## Allowed

```ts
await page.keyboard.press("ControlOrMeta+D");
await page.getByLabel("Palette").press("Alt+ControlOrMeta+D");
```

Playwright chooses the platform modifier. The opt-in check covers literal
chords in keyboard and locator presses and the key argument of page presses.
It follows stable keyboard aliases, including destructuring. Both sides of a
conditional must use the same key position. A keyboard and a locator agree,
while a page takes a selector first. A stable `const p = flag ? page : other`
counts when both branches are traced pages, so `p.keyboard.press` and
`p.locator(...).press` are checked. Mixed or unknown branches are skipped.
It skips standalone keys, computed strings and receivers it cannot trace to a Playwright fixture, a parameter typed with a named Locator import from a registration package (aliases included), or one of the pages below. Platform-specific suites can keep native shortcuts.

Pages that are not fixtures count too:

- A parameter or variable annotated with a named `Page` import from a
  registration package (aliases included). A variable may be filled in later,
  as with `let page: Page` set from a hook. As with `Locator`, a reassigned
  parameter is skipped. Unions, arrays, destructured or defaulted parameters,
  namespace-qualified types and local types called `Page` do not count.
- An awaited `newPage()` on a browser or context the rule knows: a fixture, or
  the awaited `newContext()` of a known browser.

## Related rules

- [`playwright-literals`](playwright-literals.md)

## Options

Enable this rule only in portable spec overrides. `registrationPackages` replaces
the default list containing `@playwright/test`. List modules exporting `test`.

```json
{ "registrationPackages": ["@playwright/test", "browser-kit"] }
```

Listed modules can supply both `test` and `expect` through renamed imports,
namespace members or static `require` bindings. Direct named assertions from
`@playwright/test` remain available. Fixture assertions do not affect which calls this lint checks.

## Fix

Replace the Meta modifier with `ControlOrMeta`. Preserve other modifiers and options.

## Suppression

Use `no-mistakes-disable-line` on the call or `no-mistakes-disable-file` at the top.
For one exception, place a directive above the call.

```ts
import { test } from "@playwright/test";

test("native shortcut", async ({ page }) => {
  // no-mistakes-disable-next-line playwright-no-meta-chord -- macOS only
  await page.keyboard.press("Meta+D");
});
```

## Page callbacks and locator helpers

A fixture can open a second page for a test. List its name in `pageCallbackFixtures` when its first argument is an inline callback whose first parameter is a Playwright page. For example, `["withPage"]` covers `withPage(async other => other.keyboard.press("Meta+K"))` inside a registered test. The list defaults to empty.

An inline callback passed to a local helper inherits a page from a matching
function signature such as `run: (view: Page) => void`. For imported helpers,
annotate the callback parameter directly. The rule only reads the current file.

Use the imported Playwright `Locator` type on variables or synchronous helper
returns. Without an annotation, keep the helper to one direct locator expression
on a known page or locator, such as `(view: Page) => view.getByRole("list").first()`.
