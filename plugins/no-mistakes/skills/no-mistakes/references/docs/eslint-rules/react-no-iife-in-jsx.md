# `no-mistakes/react-no-iife-in-jsx`

## Options

This rule has no options.

## Fix

Extract the expression into a named variable, helper, or component before the
JSX return.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/react-no-iife-in-jsx -- compact generated fixture
return <div>{(() => label)()}</div>;
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names
`react-no-iife-in-jsx` or `no-mistakes/react-no-iife-in-jsx`.
Directive-looking string literals do not.
