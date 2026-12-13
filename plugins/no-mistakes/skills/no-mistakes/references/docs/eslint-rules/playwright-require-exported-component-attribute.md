# `no-mistakes/playwright-require-exported-component-attribute`

## Options

- `attributes` defaults to `["data-pw"]`.
- `componentNamePattern`, `components`, and `ignoreComponents` choose exported
  components to check.
- `wrappers` recognizes configured component wrappers.
- `allowSpreadAttributes` defaults to `false` and controls whether a JSX spread
  can satisfy the attribute requirement.
- `exportTypes` limits named/default exports, and `checkAnonymousDefault`
  controls anonymous default components.

## Fix

Add one configured attribute to each returned JSX branch, or narrow the rule
configuration to the component surface that needs coverage hooks.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/playwright-require-exported-component-attribute -- presentational primitive intentionally exposes no test hook
// no-mistakes-disable-next-line playwright-require-exported-component-attribute -- presentational primitive intentionally exposes no test hook
// no-mistakes-disable-line playwright-require-exported-component-attribute -- presentational primitive intentionally exposes no test hook
// no-mistakes-disable-file playwright-require-exported-component-attribute -- presentational primitive intentionally exposes no test hook
export function Stack() { return <div />; }
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
