# `no-mistakes/playwright-defaults`

## Why

A component that passes a test-id prop into JSX needs a literal default so
static analysis can identify the selector when the caller omits the prop.

## Disallowed

```tsx
export function SaveButton({ testId }: { testId?: string }) {
  return <button data-pw={testId}>Save</button>;
}
```

```tsx
declare const id: string;

export function RowButton() {
  return <button {...{ "data-pw": id }}>Save</button>;
}
```

A spread with a statically named selector attribute and a non-literal value
reports `unanalyzable`, even when that object also spreads other props.
Spreads without a known selector key and spreads with only literal selector
values stay quiet.

## Allowed

```tsx
export function SaveButton({
  testId = "save-button",
  id,
}: {
  testId?: string;
  id?: string;
}) {
  return (
    <>
      <button data-pw={testId}>Save</button>
      <button data-pw={id ?? "save"}>Save</button>
    </>
  );
}
```

## Limits

A test-id expression wrapped in `as`, `satisfies`, `!`, or parentheses is still that expression. `"btn" as const` is a literal default. `const { testId = "btn" } = props!` is a literal default taken from the props parameter.

## Related rules

- [`playwright-literals`](playwright-literals.md) controls which dynamic forms
  remain acceptable.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-defaults.md)
