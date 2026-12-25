# `no-mistakes/playwright-require-exported-component-attribute`

## Why

An exported component is a reusable UI boundary. Requiring a selector attribute
in every returned JSX branch makes that boundary discoverable to coverage tools.

## Disallowed

```tsx
export function SaveButton() {
  return <button>Save</button>;
}
```

## Allowed

```tsx
export function SaveButton() {
  return <button data-pw="save-button">Save</button>;
}
```

## Limits

`as`, `satisfies`, and instantiation expressions on an exported component or on `memo` are transparent. A string or expression-free template key, optional chaining, one `const` alias, and `.call` or a literal-array `.apply` are the same static call when this file can see the binding. Every declarator in one `const` or `export const` statement is collected. `export const Later = Early; function Early() { return <button />; }` is still `Early`. `React.memo.apply(React, [() => <button />])` is the wrapped callback. A spread argument list is not. A computed identifier key is not a static name.

`memo(Inner)` and `memo(forwardRef(Inner))` are the component `Inner` when this file
defines it. The comparison function in `memo(Inner, areEqual)` is not a component. When a
call has a named component and an inline one, `withTheme(Layout, () => <a />)`, both are
checked. A wrapper that is not configured, or a component imported from another file, is not
judged.

Another file's re-export is not visible here.

```tsx
// button.tsx
export function Button() { return <button>Save</button>; }
```

```tsx
// index.tsx
// This file has no local component implementation for the rule to inspect.
export { Button } from "./button";
```

## Related rules

- [`playwright-require-interactive-test-id`](playwright-require-interactive-test-id.md)
  targets interactive JSX specifically.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-require-exported-component-attribute.md)
