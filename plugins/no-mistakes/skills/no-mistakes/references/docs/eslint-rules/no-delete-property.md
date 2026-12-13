# `no-mistakes/no-delete-property`

## Options

This rule has no options.

## Fix

Create an omitted copy when the field must disappear, or assign an explicit
sentinel when the shape must remain stable.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/no-delete-property -- cleanup is required by this mutable third-party object
delete externalCache[key];
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
