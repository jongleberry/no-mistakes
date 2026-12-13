# `no-mistakes/ts-preserve-null-option-defaults`

## Options

- `includePathPatterns` and `excludePathPatterns` scope files.
- `optionObjectNames` lists option variable names.
- `optionObjectNamePatterns` lists name patterns.

All lists default to empty. Object-destructuring defaults remain allowed because
they apply only to `undefined`.

## Fix

Test explicitly for `undefined` and preserve `null`; do not use `??`, `||`,
`??=`, or `||=` for a nullable option member. The same rewrite applies after
extracting the member, destructuring it, copying it through const aliases, or
reading the const from an enclosing block:

```ts
function render(options: { label?: string | null }) {
  const { label } = options;
  const alias = label;
  const chained = alias;
  return chained === undefined ? "Untitled" : chained;
}
```

For an `alias || fallback` finding, this explicit check also preserves other
falsy values such as an empty string. Keep the fallback in the conditional arm
so it is evaluated only for `undefined`. There is no automatic fix.

## Suppression

```ts
// no-mistakes-disable-next-line ts-preserve-null-option-defaults -- API contract deliberately treats null as omission
return options.label ?? "Untitled";
```

The rule also supports `no-mistakes-disable-line` and a leading
`no-mistakes-disable-file`, with a specific rule name or no rule list. Standard
ESLint suppression comments remain supported. Suppression hides a finding without
discarding the nullable facts used by later expressions.
