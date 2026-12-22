# `playwright-no-voided-locator`

## Why

Creating a Playwright locator only describes how to find an element. Discarding
it leaves the test with no assertion or action on that element.
`playwright/no-unused-locators` reports a locator call that is itself a bare
statement. It stays silent when that call is the operand of `void`, or when a
locator is stored and then discarded.

## Disallowed

```ts
import { test } from "@playwright/test";

test("save", ({ page }) => {
  void page.getByTestId("save");
  page.getByRole("button", { name: "Save" }).first();
});
```

```ts
import { test } from "@playwright/test";

test("save", ({ page }) => {
  const saveButton = () => page.locator(".save");
  const save = saveButton();
  void save;
});
```

```ts
import { test } from "@playwright/test";

test("save", ({ page }) => {
  const ready = Math.random() > 0.5;
  ready && void page.getByTestId("save");
  return void page.locator(".save");
});
```

## Allowed

```ts
import { expect, test } from "@playwright/test";

test("save", async ({ page }) => {
  const save = page.getByTestId("save");
  await expect(save).toBeEnabled();
  await save.click();
});
```

```ts
import { test } from "@playwright/test";
import { externalLocator } from "./external.js";

declare function helper(locator: unknown): void;

test("opaque", ({ page }) => {
  void externalLocator(page);
  helper(page.getByTestId("save"));
});
```

Passing a locator to a helper is allowed. The rule follows Playwright fixture
bindings, aliases, and helper returns it can resolve in the current file.
A missing argument and an explicit `undefined` use a same-file parameter
default, including through another same-file helper. `null` does not. An object
default such as `({ target } = { target: page })` binds `target` the same way
as the object argument `save({ target: page })`. A property whose value is not
a locator stays unresolved. An explicit `undefined` property uses that
parameter's default. `null` does not. It follows `const { page } = fixtures`, an
object argument such as `save({ page })` or `const boxed = { page }`, and a
same-file helper that returns the page. A write to the fixture parameter, to
`fixtures.page`, or through a `const` alias of that object, drops that binding.
A `let` or `var` alias does not. A conditional reports when either branch
is a locator, including when both branches call the same helper. A helper with
more than one return stays quiet. The rule also stays quiet when the locator's
origin is in an imported module.

## Options

`registrationPackages` selects exact import specifiers for the named `test`
export. It defaults to `["@playwright/test"]`. For example, use
`["./fixture", "@suite/fixture", "@playwright/test"]` to include both
shared modules and the SDK. The rule follows renamed imports and local
`test.extend()` bindings without opening the imported module.

Enable the rule explicitly with
`"no-mistakes/playwright-no-voided-locator": "error"`.

Listed modules can supply both `test` and `expect` through renamed imports,
namespace members or static `require` bindings. Direct named assertions from
`@playwright/test` remain available. Fixture assertions do not affect which calls this lint checks.

## Fix

Use the locator in a web-first assertion or a Playwright action. Remove the
expression if the test does not need it. The rule offers no autofix because
the intended assertion or action depends on the test.

## Suppression

```ts
import { test } from "@playwright/test";

test("save", ({ page }) => {
  // no-mistakes-disable-next-line playwright-no-voided-locator -- fixture demonstrates a discarded locator
  void page.getByTestId("save");
});
```

Use `no-mistakes-disable-line` on the same line, or place a
`no-mistakes-disable-file` directive before the first token to suppress the rule
for the file.

## Related rules

- [`test-no-unfailable-assertion`](test-no-unfailable-assertion.md) provides a type-aware advisory `discarded-locator` diagnostic.
