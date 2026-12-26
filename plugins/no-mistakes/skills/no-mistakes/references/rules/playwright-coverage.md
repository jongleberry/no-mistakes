# `playwright-coverage`

Runs Playwright route and selector coverage from `no-mistakes check`.

Registered integration tests can cover an explicitly configured finite set of
routes through [route coverage sources](../docs/configuration/integration-route-coverage.md).
The feature does not contribute selector or frontend-fetch coverage.

```yaml
rules:
  - rule: playwright-coverage
    tests:
      playwright: [web]
```

Counterexample: a page or selector is reachable in the app but has no matching
Playwright coverage.

Fix: add coverage, adjust selector config, or exclude intentional gaps.

## Imported navigation

“Navigation through `visit` is unanalyzable” means the rule found a possible
visit but could not prove that it runs on the supplied page. The diagnostic
follows `options.unanalyzable`. An earlier proven visit still counts.

Use a named import and await the call unconditionally in the test callback.
A label on a loop still leaves the visit conditional. If the visit must
always run, move it outside the loop. If a local factory contains `goto` and returns
a helper such as `export const visit = makeVisit()`, expose the visit in an
exported function as below so the rule can inspect its body.

A local function or class can also use an export list such as
`export { visit as openRoost }`. Pass the test's `page` as the first argument.

```ts
// navigation.ts
export async function visit(page: Page) {
  await page.goto("/roost");
}

export class Roost {
  constructor(private page: Page) {}
  async arrive() {
    await this.page.goto("/roost");
  }
}
```

In the test, use `await visit(page)`, `await new Roost(page).arrive()`, or
store the instance in a `const` used only for that call. Keep the page and
method stable. Remove any instance field that hides the method.

Move the visit out of branches, loops, `try` and `switch` if it always runs.
Replace computed calls such as `page["goto"](url)` with an awaited
`page.goto("/roost")` using the actual literal destination. If navigation
depends on runtime data, add a separate unconditional test for the route.

## Multiple frontend apps

With more than one `type: nextjs` project configured, each rule application
must be bound to the app it covers — either via `projects:`:

```yaml
projects:
  web:
    type: nextjs
    root: web
  admin:
    type: nextjs
    root: admin
rules:
  - rule: playwright-coverage
    projects: [web]
    tests:
      playwright: [web]
  - rule: playwright-coverage
    projects: [admin]
    tests:
      playwright: [admin]
```

or via [`tests.playwright.apps.<project>.project`](../docs/configuration/tests.md#multiple-frontend-apps).
When `tests.playwright.apps` binds every Playwright project, a single unbound
rule application fans out over those apps. An unbound rule with more than one
candidate app and no `apps` map fails with an error naming the candidates.

Set `tests.playwright.coverage.routes: false` to disable uncovered-route
findings without dropping route selection edges. Selector findings stay on
unless `coverage.selectors` is also false.

## HTML IDs

HTML `id` values are coverage candidates only when
[`tests.playwright.selectors.htmlIds`](../docs/configuration/tests.md) is enabled or
`id` is explicitly configured as a test ID or component selector attribute.
Enabling `playwright-unique-html-ids` does not add IDs to coverage; that rule
scans IDs independently so it can detect duplicates without widening
`playwright-coverage`.

## `getByTestId` and `testIdAttribute`

At max effort, `getByTestId(saveId)` and `getByTestId(ids.save)` can use a
local constant or a named export from a relative import. Use one definite
string per call. A mutable binding with several possible values cannot prove coverage.

Coverage matching is attribute-aware: a `page.getByTestId('save')` assertion only
covers an app selector whose attribute matches the test's effective
`testIdAttribute`. `no-mistakes` resolves that attribute from the Playwright
config's `use.testIdAttribute`.

When the Playwright config is built by a helper function (e.g.
`defineConfig(createPlaywrightConfig({ ... }))`), `testIdAttribute` is set inside
the helper body and cannot be read statically. `no-mistakes` then falls back to
the configured [`tests.playwright.selectors.testIds`](../docs/configuration/tests.md),
so `getByTestId('save')` still covers `data-pw="save"`. You can also declare the
attribute explicitly with
[`tests.playwright.testIdAttribute`](../docs/configuration/tests.md#testidattribute),
which takes precedence over both.

## Helper wrappers

Selector coverage does not infer wrapper bodies. Configure an argument-bearing
wrapper explicitly when a shared helper represents `getByTestId(...)`:

```yaml
tests:
  playwright:
    selectors:
      wrappers:
        - module: "@app/playwright-locators"
          export: getAsideLocator
          testIdArgument: 1
```

After configuration, a static ESM import followed by
`getAsideLocator(page, 'save')` covers the same selector as
`page.getByTestId('save')`. Import aliases, default imports, and namespace
imports are supported. Module identity follows the request's normal
JavaScript/TypeScript resolution for relative and NodeNext paths, tsconfig
aliases and `baseUrl`, package `imports`, and workspace exports. Bare packages
and package subpaths do not depend on npm, pnpm, Yarn, or Bun, and
`node_modules` is not scanned.

Resolver-equivalent declarations with different `testIdArgument` values are
ambiguous and do not create coverage.

Helpers without a declaration, shadowed bindings, dynamic arguments, CommonJS
calls, and invalid wrapper declarations do not create selector coverage. An
uncovered selector value found in an undeclared helper call still includes a
hint at that call. Either configure the wrapper or add a literal
`getByTestId(...)` assertion.

## Why and when

For an intercepting route, URL-only coverage cannot distinguish the slot from
the canonical page, so a direct navigation test does not clear the finding.
Silence that file with `// no-mistakes-disable-file playwright-coverage`,
exclude its path on the rule, or set `options.unanalyzable` to `advise` or
`ignore`. Avoid ignoring its URL pattern globally, which also silences the
canonical page. Configure `route-consistency` with `frontendRoot` to include
client route references in test plans. Without `route-consistency`, test
planning links an intercepted slot to specs that open other pages under its
owning layout and leaves out pages whose route shape matches the slot, so a
spec that directly loads `/feed/item/7` and then follows a client-side link to
`/feed/item/8` needs `route-consistency` enabled to be linked via client route
references.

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

## Options and defaults

The rule has no coverage-specific `options` block. `tests.playwright.coverage.routes`
and `.selectors` default to `true`; set either to `false` to disable that class
of finding. `tests.playwright.selectors.htmlIds` defaults to `false`, and
`tests.playwright.testIdAttribute` overrides static config discovery when set.
Shared `effort` and `unanalyzable` options apply as described below.

## Analysis

Playwright `testMatch` and `testIgnore` support static string/RegExp matchers.
Unsupported matcher values produce config-file and property-line warnings while
other checks continue; see [file matchers](../docs/configuration/tests.md#playwright-file-matchers).
When a finding names a possible test, check its project and exclusion patterns.
Use a literal match and fully known exclusions to confirm that the test runs.
A confirmed sibling can cover the same target even while another project warns.

### Which values are read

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

#### Uncertain values

An element may never get an uncertain value, so no rule reports one as an
ordinary finding. It follows `options.unanalyzable` instead, also at
`effort: max`:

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

### Effort

- Supports `low` and `max` (default `max`). **Max**: recovers identifier, helper, ternary, map, and imported bindings into exact test IDs before judging selector coverage; route coverage is unchanged. **Low**: accepts only string-literal attributes and props with literal defaults and routes other selector shapes to `unanalyzable`. No partner rule is required; if any application is not `low`, the invocation stays at `max`.

`effort: max` is the default. It recovers identifier, helper, ternary, object
map, and imported bindings into exact test IDs before judging selector
coverage. Route coverage is unchanged.

At effective `effort: low`, selector coverage accepts only:

- a string literal attribute, including JSX `data-testid={"save"}`
- a prop whose default is a string literal, matching `playwright-literals`

```tsx
<button data-testid="save-profile" />
<button data-testid={"cancel-profile"} />
function SaveButton({ testId = "save-button" }) {
  return <button data-testid={testId} />;
}
```

Every other selector shape is unanalyzable: an identifier without a literal
default, a ternary or logical leaf, a template, a helper call, or a
cross-file binding. Those shapes are not uncovered-selector findings. The
diagnostic names the rewrite:

```text
web/app/page.tsx:12: selector [data-testid="{id}"] is unanalyzable at effort low; use a literal test id such as data-testid="save-button", or a prop with a literal default
```

The shared `unanalyzable` policy controls that diagnostic: `report` fails,
`advise` emits a non-failing advisory, and `ignore` skips it. Rejected shapes
are never selector coverage evidence under any of those policies.

These syntax proofs do not require a companion rule. The rule checks each
selector once, so if any enabled application of this rule is not `low`, the
invocation stays at `max`. The low grammar is a findings filter: recovered
exact IDs are unanalyzable rather than uncovered hits. Identifier recovery
itself is skipped only when every Playwright selector consumer in the
invocation is effectively `low`.

Suppress a low-effort shape on its own line:

```tsx
// no-mistakes-disable-next-line playwright-coverage
<button data-testid={id} />
```

### Unanalyzable inputs

At max effort, `options.unanalyzable` decides about
[uncertain values](#uncertain-values), and selectors without any readable value
are skipped in the missing-coverage check:

```text
web/app/row.tsx:8: selector [data-testid="row-empty"] is not covered by a Playwright locator, but this is unanalyzable: a call, a computed key or a later write decides whether the element gets this value; use a literal or a constant
```

At low effort, the option decides about every value that is not a literal.

- Inputs this rule cannot prove (at low effort, selectors given by an identifier without a literal default, a ternary, template, helper call, or cross-file binding) follow `options.unanalyzable`:
  - `report` (default): fails as a finding, e.g. `web/app/page.tsx:12: selector [data-testid="{id}"] is unanalyzable at effort low`.
  - `advise`: a non-failing advisory.
  - `ignore`: omitted.

  Definite violations remain findings under every policy.

## Valid example

```yaml
# .no-mistakes.yml
projects:
  web:
    type: nextjs
    root: web
tests:
  playwright:
    configs: playwright.config.ts
    selectors:
      testIds: [data-pw]
rules:
  - rule: playwright-coverage
    tests:
      playwright: [web]
```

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

```yaml
# .no-mistakes.yml
projects:
  web:
    type: nextjs
    root: web
tests:
  playwright:
    configs: playwright.config.ts
    selectors:
      testIds: [data-pw]
rules:
  - rule: playwright-coverage
    tests:
      playwright: [web]
```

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

## Fix

Add a static route/navigation or selector assertion, configure the correct
frontend app and selector roots, or disable only the intentionally untested
coverage class.

## Suppression

Use a top-of-file `no-mistakes-disable-file playwright-coverage` directive for
an intentional whole-file exception. Prefer `coverage.routes: false`,
`coverage.selectors: false`, or a narrower app/selector scope when the policy
does not apply to the entire rule.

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
