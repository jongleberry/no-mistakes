# `no-mistakes/test-no-style-class-assertion`

## Fix

Assert observable behavior instead of styling classes:

- visibility: `toBeVisible()` / `not.toBeVisible()`;
- semantics: the accessible name or role (`getByRole`, `toHaveAccessibleName`);
- accessibility state: an `aria-*` attribute (`aria-expanded`, `aria-selected`,
  `aria-current`);
- explicit component state: a `data-*` attribute the component sets for its
  state (such as `toHaveAttribute("data-state", "open")`).

## Options

Enable this opt-in rule with `"no-mistakes/test-no-style-class-assertion": "error"`.
It checks `.test` and `.spec` files with JS, TS, JSX, TSX, and their CommonJS
and ESM extensions. This rule has no options. It is disabled by default in both
presets.

## Suppression

When a test's subject genuinely is the class string itself (for example, code
that merges or parses class names), suppress the assertion with a
reason-bearing `no-mistakes-disable-*` directive. Directives without a
non-empty `-- <reason>` do not suppress this rule.

```tsx
// class-parser.test.tsx
// no-mistakes-disable-next-line test-no-style-class-assertion -- verifies class string merging utility
expect(el.className).toBe("btn btn-primary");
```

Use `no-mistakes-disable-line` on the finding line or `no-mistakes-disable-file`
before the first code token, each with `-- <reason>`, for single-line or
file-wide suppressions.
