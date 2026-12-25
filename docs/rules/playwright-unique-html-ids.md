# `playwright-unique-html-ids`

Requires unique HTML `id` values in Playwright selector analysis.

Counterexample: two rendered elements use `id="submit"`.

## Why and when

Use this rule when HTML IDs are used as DOM hooks, fragment targets, labels, or
accessibility relationships and must remain unique within the analyzed app.

## What it catches/requires

Every selected literal HTML `id` value must have one owner in the rule's
analyzed surface. The rule is independent of Playwright test-ID coverage.

Components are read from the selector roots, which default to the Next.js app or
to `app`. A root without a source file gives an advisory, so a repository with
its components in `src` does not look clean while no HTML IDs were compared.

## Valid example

```tsx
// next.config.ts
export default {};

// app/page.tsx
export default function Page() {
  return (
    <>
      <label htmlFor="email">Email</label>
      <input id="email" />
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
      <section id="results" />
      <aside id="results" />
    </>
  );
}
```

## Limitations

Playwright file discovery skips a directory segment named `.git`,
`node_modules`, `target`, `dist`, `build`, `coverage`, or `test-results`,
even when the file is tracked. Duplicate HTML IDs that live only under
`src/components/build/` are not reported.

```tsx
// src/components/build/Results.tsx
<section id="results" />
<aside id="results" />
```

## Related rules

[`playwright-unique-test-ids`](playwright-unique-test-ids.md) checks configured
test-ID values, while [`playwright-coverage`](playwright-coverage.md) checks
whether routes and selectors have test evidence.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/playwright-unique-html-ids.md).
