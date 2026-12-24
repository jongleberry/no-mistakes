# `playwright-coverage`

Runs Playwright route and selector coverage from `no-mistakes check`.

A spec visiting `/orders` through an unresolved `testMatch` alone leaves
coverage uncertain. The finding identifies the candidate file. If a sibling
project definitely selects that spec, the same navigation covers the route.

Registered integration tests can cover an explicitly configured finite set of
routes through [route coverage sources](../configuration/integration-route-coverage.md).
The feature does not contribute selector or frontend-fetch coverage.

Counterexample: a page or selector is reachable in the app but has no matching
Playwright coverage.

## Why and when

Use this rule on a Next.js or Playwright surface so it helps prevent
shipping a new App Router page or stable selector that no test navigates to
or asserts. It only covers candidates the analyzer can resolve statically
from the configured app and test roots. A passing suite is not evidence that
every route is exercised. It is especially useful before shipping a new
page, selector, or second frontend app.

## What it catches/requires

The configured Playwright project must cover every selected route and selector
candidate. Route and selector coverage are independent, and the rule only uses
static relationships it can resolve from the configured app and test roots.

## Valid example

```ts
// playwright.config.ts
import { defineConfig } from '@playwright/test';
export default defineConfig({
  testDir: './tests/e2e',
  use: { testIdAttribute: 'data-pw' },
  projects: [{ name: 'web' }],
});
```

```tsx
// web/app/profile/page.tsx
export default function ProfilePage() {
  return <button data-pw="save-profile">Save</button>;
}
```

```ts
// tests/e2e/profile.spec.ts
import { test } from '@playwright/test';
test('saves a profile', async ({ page }) => {
  await page.goto('/profile');
  await page.getByTestId('save-profile').click();
});
```

## Counterexample

```ts
// playwright.config.ts
import { defineConfig } from '@playwright/test';
export default defineConfig({
  testDir: './tests/e2e',
  use: { testIdAttribute: 'data-pw' },
  projects: [{ name: 'web' }],
});
```

```tsx
// web/app/profile/page.tsx
export default function ProfilePage() {
  return <button data-pw="save-profile">Save</button>;
}
```

```ts
// tests/e2e/profile.spec.ts
import { test } from '@playwright/test';
test('saves a profile', async ({ page }) => {
  await page.goto('/profile');
  // Navigation covers the route, but no assertion covers save-profile.
});
```

The route is covered; its `data-pw="save-profile"` selector is uncovered.

## Which values are read

A selector counts when its value can be read from the source without running it:

- a string or template literal written in the attribute, the string branches of
  a ternary or logical expression, and a prop's literal default
- a name bound to a string. A name declared at the top level of a module, in the
  file or imported, gives an uncertain value when something writes it later
- inside a function or block, every string assigned to such a name adds a value.
  Assigning `null` or `undefined` adds nothing. Assigning anything else hides
  the name's strings when the write always runs and nothing reads the name
  before it. Such a write is a plain
  assignment, `+=`, `++` or destructuring that stands directly where the name is
  declared. The head of a `for…of` or `for…in` there counts too. A write inside
  `if`, `switch`, a loop, `try` or a nested function hides nothing. Neither does
  one with `??=`, `||=` or `&&=`
- one member of an object literal (`IDS.save`, `IDS["save"]`), or every member
  for a computed read such as `IDS[kind]`
- a direct call of a function declared in the file, or of an unchanged `const`
  function: the strings it returns. Reaching the end of the body, or returning
  `null` or `undefined`, adds no string. A function with parameters gives
  uncertain values, unless one string is all that it can return, because what
  one call returns says nothing of another
- the same forms imported by name or as a default, including a name exported
  with `export { NAME }`

A function or a computed read that can give several strings may give a
different one each time, so the unique-selector rules do not count two of its
evaluations against each other. One evaluation used twice (`const id =
toneId(on)` on two elements) still counts, and so do calls of the same
function whose arguments are all the same literals.

### Uncertain values

An element may never get an uncertain value, so no rule reports one as an
ordinary finding. It is reported as unanalyzable instead, and the rule's options
decide whether that fails:

- `playwright-coverage` says that the value has no locator
- the unique-selector rules say that it may repeat the value of another element.
  Two elements that share one evaluation are a definite duplicate, unless the
  function can also return something that cannot be read

Test plans and Playwright edges use uncertain values like any other, so a spec
that looks for one of them is selected.

Only relative import paths are followed, not tsconfig aliases, packages, or
`export ... from`. Names are resolved by scope, so a prop or parameter that
shadows a constant is not read as that constant. No named member is read from an
object with a written member, and nothing from a member that a later spread may
replace, from a missing key, from a whole object or function, or from a function
that returns its argument. A computed read still gives the object literal's
strings after a member write. The string of a member that is written by name in
a top-level object is uncertain, and so are the strings of a reassigned object.

## Limitations

Playwright file discovery skips a directory segment named `.git`,
`node_modules`, `target`, `dist`, `build`, `coverage`, or `test-results`,
even when the file is tracked. `node_modules` is already not scanned; the
other names are dropped the same way. A violation that lives only under
`src/components/build/` is not reported.

```tsx
// src/components/build/SaveButton.tsx
<button data-pw="save-profile">Save</button>
```

## Related rules

See [`playwright-prefer-test-id-locators`](playwright-prefer-test-id-locators.md)
for locator quality and [`playwright-unique-test-ids`](playwright-unique-test-ids.md)
for selector identity. [`playwright-unique-html-ids`](playwright-unique-html-ids.md)
checks HTML IDs independently.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/playwright-coverage.md).
