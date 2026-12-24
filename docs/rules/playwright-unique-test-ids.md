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
