# `no-mistakes/no-global-fetch-outside-helper`

## Options

The schema accepts an options object.

```js
{
  rules: {
    "no-mistakes/no-global-fetch-outside-helper": ["error", {
      checkedPathPatterns: ["web/**"],
      allowedPathPatterns: ["web/lib/api/**"]
    }]
  }
}
```

- `checkedPathPatterns` scopes files in which global `fetch` is banned.
- `allowedPathPatterns` exempts the helper paths where global `fetch` may be
  called.

Both lists default to empty, so repositories opt into the boundary explicitly.

`globalThis`, `window`, `self`, and `global` `fetch`, a string or expression-free template member, a single `const` alias, `const { fetch }` from those roots, an optional call, and `.call` or a literal-array `.apply` are the same call.

## Fix

Move the request into an allowed client/helper module and call that wrapper from
application code.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/no-global-fetch-outside-helper -- service worker must call fetch directly
await fetch(request);
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
