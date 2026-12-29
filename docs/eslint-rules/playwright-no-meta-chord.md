# `playwright-no-meta-chord`

## Why

An explicit parameter type imported as Playwright’s `Locator` identifies a shortcut target even outside a test callback. Import aliases work too.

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
Helpers and hooks often hold pages that are not fixtures, so a parameter or
variable annotated with the `Page` type imported from a configured Playwright
module, and an awaited `newPage()` on a known browser or context, are pages too.
It skips standalone keys, computed strings and receivers it cannot trace to
a Playwright fixture, such a page or an explicitly typed Locator parameter. Platform-specific suites can keep native shortcuts.

## Related rules

- [`playwright-literals`](playwright-literals.md)

## Shared fixtures

`registrationPackages` replaces the default `["@playwright/test"]` list of exact test sources.

Listed modules can supply both `test` and `expect` through renamed imports,
namespace members or static `require` bindings. Direct named assertions from
`@playwright/test` remain available. Fixture assertions do not affect which calls this lint checks.

## Page callbacks and locator helpers

A fixture can open a second page for another user. A shortcut on that page needs the same portability check as one on the main page. The rule also follows typed locator variables and simple local helpers that return locators.

A helper declared in the same file can give an inline callback a Playwright
`Page` parameter. The rule follows that page through keyboard and locator
presses. A synchronous helper can also identify a locator through its imported
`Locator` return type or a direct locator chain on a known page. Imported
callback helpers leave the parameter type unknown to this single-file rule.
