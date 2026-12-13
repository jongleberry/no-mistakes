# `no-mistakes/no-top-level-await`

## Options

```js
{
  rules: {
    'no-mistakes/no-top-level-await': ['error', {
      allowInImportMetaMain: true,
    }],
  },
}
```

`allowInImportMetaMain` defaults to `true`: awaits within the consequent of a
direct `if (import.meta.main)` are allowed, including nested blocks. Parentheses
and TypeScript assertion, non-null, `satisfies`, and instantiation wrappers
around the condition are accepted. The test,
`else` branch, negated tests, computed properties and compound tests do not earn
an exemption. Set this option to `false` to report guarded awaits too.

`message` replaces the diagnostic with project-specific guidance. Use flat-config
`files` and `ignores` to exempt dedicated scripts or entrypoints:

```js
{
  files: ['src/**/*.{ts,mts}'],
  ignores: ['src/entrypoint.mts'],
  rules: { 'no-mistakes/no-top-level-await': 'error' },
}
```

## Fix

Move initialization into an exported async function and await it from an
entrypoint. There is no automatic fix: wrapping code can change export and
initialization semantics.

## Suppression

Use a narrow directive with a reason:

```ts
// no-mistakes-disable-next-line no-top-level-await -- dedicated runtime entrypoint
await initialize();
```

`no-mistakes-disable-line` and a leading `no-mistakes-disable-file` also work,
with either the short rule name or `no-mistakes/no-top-level-await`.
