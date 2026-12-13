# `no-mistakes/no-placeholder-never-type-exports`

## Options

This rule has no options.

## Fix

Define the real exported contract or remove the temporary export until the
surface exists.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/no-placeholder-never-type-exports -- intentional impossible state used by a generated compatibility declaration
export type ImpossibleLegacyState = never;
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
