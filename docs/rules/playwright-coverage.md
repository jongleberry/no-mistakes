# `playwright-coverage`

Runs Playwright route and selector coverage from `no-mistakes check`.

A test that calls `page.getByTestId(saveId)` can cover a button even when
`saveId` is a string constant imported from a nearby module. A local binding
of the same name takes precedence. Several possible values do not prove coverage.

An imported function that awaits `page.goto("/orders")` on its page parameter
can establish coverage when a test calls it. Importing the function alone
leaves the route uncovered.

A test inside `test.describe` can await a re-exported helper or call
`const orders = new Orders(page); await orders.open()`. A constructor assignment
such as `this.page = page` identifies the browser page. Extra statements such
as an assertion after the visit preserve that evidence. A reassigned receiver,
a conditional visit or a computed destination leaves coverage unproven. The
rule identifies uncertain navigation at the call site. If a helper opens
two pages in sequence, both visits belong to its caller. A later conditional
visit leaves the earlier proven visit intact.

A label preserves the control flow of its body. In a labeled loop, the
body may never run. The rule reports an awaited navigation helper there as
unanalyzable. It also reports `await visit(page)` when the imported binding
comes from `export const visit = makeVisit()` and the local factory contains
a `goto` call. A factory that only takes screenshots stays silent, even if
the test passes its page. Calls without the test page also stay silent.

A spec visiting `/orders` through an unresolved `testMatch` alone leaves
coverage uncertain. The finding identifies the candidate file. If a sibling
project definitely selects that spec, the same navigation covers the route.

Registered integration tests can cover an explicitly configured finite set of
routes through [route coverage sources](../configuration/integration-route-coverage.md).
The feature does not contribute selector or frontend-fetch coverage.

Counterexample: a page or selector is reachable in the app but has no matching
Playwright coverage.

## Why and when

A direct visit to a photo URL can render a standalone page. Following a link
in the feed can render that photo in an intercepted slot instead. The URL
alone cannot prove that the test exercised the slot, so the rule treats
coverage of that file as unanalyzable. Without `route-consistency` (configured
with `frontendRoot`), test planning links an intercepted slot to specs that open
other pages under its owning layout and leaves out pages whose route shape
matches the slot, so a spec that directly loads `/feed/item/7` and then follows
a client-side link to `/feed/item/8` needs `route-consistency` enabled to be
linked via client route references.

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
- inside a function or block, a name holds its first value and then what each
  write gives it, in source order. Assigning `null` or `undefined` adds no
  string. A plain assignment or a destructuring always runs when it stands
  directly where the name is declared and nothing reads the name before it. It
  starts again from what it gives, which is no string when that cannot be read,
  and later writes still count. A write inside `if`, `switch`, a loop, `try` or a
  nested function, in the head of a `for…of` or `for…in`, or with `??=`, `||=` or
  `&&=`, only adds to what came before
- a write made from the name keeps the old strings. They stay as they were when
  the name can be its result (`id || next`, `flag ? "new" : id`), and are
  uncertain when the name is only used (`id + "-x"`, `id += "-x"`,
  `format(id)`), also as a destructuring default (`{ id = id }`)
- when a function declaration reads the name, a write outside it keeps the
  earlier strings, as uncertain
- one member of an object literal: `IDS.save`, `IDS["save"]`, `STEPS[1]`, also
  with `?.` or backticks, `IDS[KEY]` when `KEY` is a string or number constant
  of the same file, and `const { save } = IDS`
- every non-computed member for any other computed read, such as `IDS[kind]`. They are
  uncertain when the key is imported, a member of an `enum` or a member of
  another object literal, because such a key names one member only
- a direct call of a function declared in the file, or of an unchanged `const`
  function: the strings it returns. Reaching the end of the body, or returning
  `null` or `undefined`, adds no string. A function with parameters gives
  uncertain values, unless its only return is sure to be a string: a literal, a
  template without a placeholder, a member, a call, or a constant of the same
  file set to such a string. An imported constant stays uncertain, because what
  one call returns says nothing of another
- the same forms imported by name or as a default, including a name exported
  with `export { NAME }`

A function that can give several strings may give a different one each time,
and so may a computed read of an object with several members, even when only one
of them can be read. The unique-selector rules therefore do not count two such
evaluations against each other. One evaluation used twice (`const id =
toneId(on)` on two elements) still counts, and so do calls of the same
function whose arguments are all the same literals.

### Uncertain values

An element may never get an uncertain value, so no rule reports one as an
ordinary finding. It is reported as unanalyzable instead, and the rule's options
decide whether that fails:

- `playwright-coverage` says that the value has no locator, or names the candidate test files when test selection could not be confirmed
- the unique-selector rules say that it may repeat the value of another element.
  Two elements that share one evaluation are a definite duplicate, unless the
  function can also return something that cannot be read

Test plans and Playwright edges use uncertain values like any other, so a spec
that looks for one of them is selected.

Only relative import paths are followed, not tsconfig aliases, packages, or
`export ... from`. Names are resolved by scope, so a prop or parameter that
shadows a constant is not read as that constant.

A named read such as `IDS.save`, `IDS["save"]` or `const { save } = IDS`
keeps only the candidate for `save` when the map has a getter or setter.
That candidate is uncertain because an accessor can change another member.
A named read of an imported map is also uncertain when the exporting or
importing file passes the map to other code, even to `Object.keys(IDS)`.
Use an immutable string constant when the check needs a definite ID.

No named member is read from an
object with a written member, and nothing from a member that a later spread may
replace, from a missing key, from a whole object or function, or from a function
that returns its argument. In brackets (`IDS["save"]`), a hidden member gives every
member, uncertain. A member of a member (`IDS.form.save`), a member with a computed key (`{ [Kind.A]: "a-id" }`; a string-literal computed key such as `["a-b"]` is only read by name, not by `IDS[kind]`), an array (`LIST[0]`),
an `enum`, `Object.freeze({ … })`, `import * as IDS`, and a destructured name
that is nested, has a default or comes from an array are not read. A computed
read still gives the object literal's strings after a member write. The string of a member
that is written by name in a top-level object is uncertain. So are the strings of a reassigned object or
function that is top-level, or that a write may or may not replace.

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
