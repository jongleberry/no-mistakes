# `no-mistakes/ts-no-const-aliases`

## Options

- `unanalyzable` is `"finding"` or `"ignore"`. It defaults to `"finding"`.
  A value import-equals whose right-hand side is not one identifier
  (`accounts.createUser`, `require("./accounts")`) is reported instead of
  passing silently. `"ignore"` reports only definite aliases.

## Fix

Use the original value name directly, or keep the declaration only when it
performs a meaningful transformation.

## Suppression

`no-mistakes-disable-file` must be the first token in the file. The three comments below are separate forms.

```ts
// no-mistakes-disable-file no-mistakes/ts-no-const-aliases -- compatibility names for this module
```

```ts
// no-mistakes-disable-next-line no-mistakes/ts-no-const-aliases -- stable compatibility name
import createAccount = createUser;
```

```ts
import makeAccount = createUser; // no-mistakes-disable-line no-mistakes/ts-no-const-aliases -- stable compatibility name
```

Standard ESLint and Oxlint disable comments also apply.
