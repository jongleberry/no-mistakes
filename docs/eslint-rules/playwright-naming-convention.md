# `no-mistakes/playwright-naming-convention`

## Why

A consistent test-id vocabulary makes selectors legible and reduces accidental
near-duplicates.

## Disallowed

```tsx
<button data-pw="SaveButton">Save</button>
```

## Allowed

```tsx
<button data-pw="save-button">Save</button>
```

## Related rules

- [`playwright-no-empty`](playwright-no-empty.md) rejects empty values.
- [`playwright-unique`](playwright-unique.md) rejects duplicates in a file.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-naming-convention.md)
