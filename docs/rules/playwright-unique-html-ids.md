# `playwright-unique-html-ids`

Requires unique HTML `id` values in Playwright selector analysis.

Counterexample: two rendered elements use `id="submit"`.

## Why and when

Use this rule when HTML IDs are used as DOM hooks, fragment targets, labels, or
accessibility relationships and must remain unique within the analyzed app.

## What it catches/requires

Every selected literal HTML `id` value must have one owner in the rule's
analyzed surface. The rule is independent of Playwright test-ID coverage.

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

## Which values are read

A selector counts when its value can be read from the source without running it:

- a string or template literal written in the attribute, the string branches of
  a ternary or logical expression, and a prop's literal default
- a name from any enclosing scope that is bound to a string; when the name is
  also assigned, every assigned value must be a string, `null`, or `undefined`
- one member of an object literal (`IDS.save`, `IDS["save"]`), or every member
  for a computed read such as `IDS[kind]`
- a direct call of a function declared in the file, or of an unchanged `const`
  function: the strings it returns
- the same forms imported by name or as a default, including a name exported
  with `export { NAME }`

Only relative import paths are followed, not tsconfig aliases, packages, or
`export ... from`. Names are resolved by scope, so a prop or parameter that
shadows a constant is not read as that constant. Nothing is read from an object
that is written to, from a member that a later spread may replace, from a
missing key, from a whole object or function, or from a function that returns
its argument.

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
