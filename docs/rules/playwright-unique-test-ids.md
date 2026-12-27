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
When a component passes an imported ID map to another function, that function
can change the map. A read through a second name for the same map then
cannot prove a duplicate.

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
shadows a constant is not read as that constant. No named member is read from an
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
