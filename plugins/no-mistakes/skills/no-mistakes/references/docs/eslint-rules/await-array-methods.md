# `no-mistakes/await-array-methods`

## Options

This rule has no options.

A string or expression-free template method name, an optional call, a single `const` alias of the array, and `.call` or a literal-array `.apply` are the same method.

## Fix

Remove the unnecessary `await`, or collect async work with `map` and await
`Promise.all` (or use an explicit sequential loop).

## Suppression

```ts
const values = [2, 1];

// eslint-disable-next-line no-mistakes/await-array-methods -- compatibility code; no async callback
await values.sort();
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
