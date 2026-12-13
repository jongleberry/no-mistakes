# `no-mistakes/playwright-unique`

## Why

Duplicate literal test IDs within one file make selectors ambiguous and weaken
coverage evidence.

## Disallowed

```tsx
<><button data-pw="save">Save</button><button data-pw="save">Save all</button></>;
```

## Allowed

```tsx
<><button data-pw="save">Save</button><button data-pw="save-all">Save all</button></>;
```

## Related rules

- [`playwright-naming-convention`](playwright-naming-convention.md) keeps the
  resulting identifiers consistent.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-unique.md)
