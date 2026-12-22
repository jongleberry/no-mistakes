# `playwright-no-voided-locator`

## Why

Creating a Playwright locator only describes how to find an element. Discarding
it leaves the test with no assertion or action on that element.
`playwright/no-unused-locators` reports a locator call that is itself a bare
statement. It stays silent when that call is the operand of `void`, or when a
locator is stored and then discarded.

## Shared fixtures

`registrationPackages` selects exact import specifiers for `test`, including
relative paths and aliases. The default is `["@playwright/test"]`. Include
that package in a custom list to keep direct registrations. The lint follows
renamed imports and local `test.extend({})` bindings within the file. It
never opens the imported module.

Listed modules can supply both `test` and `expect` through renamed imports,
namespace members or static `require` bindings. Direct named assertions from
`@playwright/test` remain available. Fixture assertions do not affect which calls this lint checks.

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

## Related rules

- [`test-no-unfailable-assertion`](test-no-unfailable-assertion.md) provides a type-aware advisory `discarded-locator` diagnostic.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-no-voided-locator.md)
