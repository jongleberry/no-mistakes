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
