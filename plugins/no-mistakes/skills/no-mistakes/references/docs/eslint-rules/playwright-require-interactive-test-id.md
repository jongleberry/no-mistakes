# `no-mistakes/playwright-require-interactive-test-id`

## Options

- `selectorAttributes` lists acceptable test-id attributes; it defaults to
  `["data-testid", "data-pw"]`.
- `interactiveComponents` adds component names considered interactive. Entries
  may be exact names or `/regex/` patterns.
- `slotProps` lists slot-mode props on those configured components. It defaults
  to `["asChild"]`; an explicit list replaces that default, and `[]` disables
  slot recognition. Shorthand props and statically truthy literals enable slot
  mode; false, null, zero, empty strings, and dynamic expressions do not.
- `unanalyzable` is `finding` or `ignore`. It defaults to `finding`. A JSX tag
  whose component is a dynamic member of a `require` or import reports
  `unanalyzable` when the element is not otherwise interactive and has no
  selector. `<UI.Action />` does too when `UI` is `require(componentPackage)`.
  `const Action = UI[componentName]` after `import UI from "./ui"` reports
  `unanalyzable` as well. A lowercase or hyphenated tag such as `<main />` is
  intrinsic, so a binding of that name does not make the tag unanalyzable.
  When `interactiveComponents` is missing or empty, an opaque component stays
  quiet: no configured name could match, so the missing binding cannot change
  the result.
  `<UI.Card />` does not look up the property name `Card` as its own binding.

The slot example above uses the default slot prop and selector attributes:

```js
{ interactiveComponents: ["Button"] }
```

For a different slot prop and selector attribute:

```js
{
  "no-mistakes/playwright-require-interactive-test-id": ["error", {
    interactiveComponents: ["Button"],
    slotProps: ["renderChild"],
    selectorAttributes: ["data-qa"],
  }],
}
```

A TypeScript assertion or non-null assertion around a literal slot prop or
selector preserves its static value. A non-null assertion on a dynamic value
does not turn it into a literal selector.

## Fix

Add a configured literal test ID to the interactive element, or configure a
project-specific interactive component name.

For a slot, add the literal ID to the parent. If a spread precedes the slot or
selector prop, write the explicit prop after that spread so its value is known.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/playwright-require-interactive-test-id -- decorative control is deliberately not automation-facing
// no-mistakes-disable-next-line playwright-require-interactive-test-id -- decorative control is deliberately not automation-facing
// no-mistakes-disable-line playwright-require-interactive-test-id -- decorative control is deliberately not automation-facing
// no-mistakes-disable-file playwright-require-interactive-test-id -- decorative control is deliberately not automation-facing
const decorative = <button onClick={animate}>Play</button>;
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
