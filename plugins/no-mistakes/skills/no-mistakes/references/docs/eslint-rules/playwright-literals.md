# `no-mistakes/playwright-literals`

## Options

- `selectorAttributes` lists attributes treated as test IDs; it defaults to
  `["data-testid", "data-pw"]`.
- `allowDefaultedProps` permits a prop with a literal default; it defaults to
  `true`.
- `allowStaticTemplates` defaults to `false`. Enable it to permit interpolated
  templates that contain a nonempty literal fragment. Templates without
  substitutions already count as literals.

## Fix

Use a literal selector, or expose a prop with a literal default when a component
needs a controlled override.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/playwright-literals -- generated rows require runtime ids
// no-mistakes-disable-next-line playwright-literals -- generated rows require runtime ids
// no-mistakes-disable-line playwright-literals -- generated rows require runtime ids
// no-mistakes-disable-file playwright-literals -- generated rows require runtime ids
return <button data-pw={`row-${row.id}`}>Open</button>;
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
