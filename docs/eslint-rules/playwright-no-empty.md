# `no-mistakes/playwright-no-empty`

## Why

An empty test ID is neither a stable selector nor meaningful coverage evidence.

## Disallowed

```tsx
<button data-pw="">Save</button>
```

## Allowed

```tsx
<button data-pw="save-button">Save</button>
```

## Related rules

- [`playwright-naming-convention`](playwright-naming-convention.md) validates
  the non-empty value's naming style.
