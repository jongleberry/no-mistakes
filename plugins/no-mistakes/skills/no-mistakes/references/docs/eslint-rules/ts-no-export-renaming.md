# `no-mistakes/ts-no-export-renaming`

## Options

- `allowDefaultReExports` permits default re-exports; it defaults to `false`.
- `includePathPatterns` scopes files to check; it defaults to all files.
- `unanalyzable` is `"finding"` or `"ignore"`. It defaults to `"finding"`.
  An `export import`, `exports.Name`, or `module.exports.Name` write whose
  right-hand side is not one identifier is reported instead of passing
  silently. `"ignore"` reports only definite renames.

## Fix

Export the original value name, or rename the declaration itself so source and
public API use the same symbol.

## Suppression

`no-mistakes-disable-file` must be the first token in the file. The three comments below are separate forms.

```ts
// no-mistakes-disable-file no-mistakes/ts-no-export-renaming -- public compatibility aliases for this module
```

```ts
// no-mistakes-disable-next-line no-mistakes/ts-no-export-renaming -- public compatibility alias
export import makeUser = createUser;
```

```ts
exports.publishUser = createUser; // no-mistakes-disable-line no-mistakes/ts-no-export-renaming -- public compatibility alias
```

Standard ESLint and Oxlint disable comments also apply.
