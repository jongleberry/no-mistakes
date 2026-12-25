# `playwright-unique-test-ids`

Requires unique configured test ID values in Playwright selector analysis.

Counterexample: two components in the same analyzed surface use
`data-testid="save"`.

## Why and when

Use this rule when `data-testid`, `data-pw`, or another configured test hook is
the stable contract between components and Playwright tests.

## What it catches/requires

Each configured test-ID value must identify at most one component in the rule's
analyzed surface. App bindings define the surface; duplicate values in two
independent apps are allowed when each rule application is app-scoped.

Components are read from the selector roots, which default to the Next.js app or
to `app`. A root without a source file gives an advisory, so a repository with
its components in `src` does not look clean while no test IDs were compared.

## Valid example

```tsx
// next.config.ts
export default {};

// app/page.tsx
export default function Page() {
  return (
    <>
      <button data-pw="save-profile">Save</button>
      <button data-pw="cancel-profile">Cancel</button>
    </>
  );
}
```

## Counterexample

```tsx
// next.config.ts
export default {};

// app/page.tsx
export default function Page() {
  return (
    <>
      <SaveButton data-pw="save" />
      <DeleteButton data-pw="save" />
    </>
  );
}
```

## Limitations

Playwright file discovery skips a directory segment named `.git`,
`node_modules`, `target`, `dist`, `build`, `coverage`, or `test-results`,
even when the file is tracked. Duplicate test IDs that live only under
`src/components/build/` are not reported.

```tsx
// src/components/build/SaveButton.tsx and src/components/build/DeleteButton.tsx
<button data-pw="save" />
<button data-pw="save" />
```

## Related rules

[`playwright-prefer-test-id-locators`](playwright-prefer-test-id-locators.md)
encourages using these hooks; [`playwright-coverage`](playwright-coverage.md)
checks that tested hooks are actually exercised.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/playwright-unique-test-ids.md).
