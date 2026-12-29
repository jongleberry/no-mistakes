# `playwright-prefer-test-id-locators`

Flags Playwright text locators that could use an existing configured test ID.

Counterexample: a spec clicks `page.getByRole("button", { name: "Save" })`
when the matched app element exposes `data-pw="save-button"`.

A local fixture such as `const it = base.extend({})` or
`const scenario = mergeTests(a, b)` keeps the locator in the same test as
its navigation. An unrelated function named `it` does not register a test.

This rule is graph-backed. It only reports when Playwright route or adjacent
selector analysis can connect the locator to an app element with a configured
test ID.

## Why and when

Use this rule when copy or layout changes make text locators brittle, while
the application already exposes stable test IDs for the same control.

## What it catches/requires

It reports a text-based Playwright locator only when graph-backed selector
analysis connects it to an existing configured test ID. It does not demand
test IDs for every accessible role or text locator.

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
  return <button data-pw="save-button">Save</button>;
}
```

```ts
// tests/e2e/profile.spec.ts
import { test } from '@playwright/test';
test('saves a profile', async ({ page }) => {
  await page.goto('/profile');
  await page.getByRole('button', { name: 'Save' }).click();
});
```

The button has a stable test ID, so the role locator is reported.

## Limitations

Playwright file discovery skips a directory segment named `.git`,
`node_modules`, `target`, `dist`, `build`, `coverage`, or `test-results`,
even when the file is tracked. A text locator whose only match lives under
`src/components/build/` is not reported.

```tsx
// src/components/build/SaveButton.tsx
<button data-pw="save-button">Save</button>
```

```ts
// src/components/build/save.spec.ts
await page.getByRole("button", { name: "Save" }).click();
```

## Related rules

[`playwright-coverage`](playwright-coverage.md) checks whether selectors are
covered; [`playwright-unique-test-ids`](playwright-unique-test-ids.md) checks
that the chosen IDs are unambiguous.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/playwright-prefer-test-id-locators.md).
