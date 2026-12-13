# `no-mistakes/nextjs-static-fetch-url`

## Options

This rule has no options.

The rule recognizes global `fetch`, including static member access on
`globalThis`, `window`, `self`, and `global`, and `const` aliases or destructured bindings
of those references. Optional calls are supported.

For `.call` and `.apply`, the rule checks the forwarded URL position. An opaque argument list or a spread that can occupy the URL position
produces a finding for a recognized `fetch` target.

## Fix

Use a literal URL or an expression-free template. Put dynamic routing behind a
small static wrapper when the relationship should be analyzable.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/nextjs-static-fetch-url -- proxy forwards a dynamic resource path
await fetch(resourceUrl);
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
