# `no-mistakes/playwright-no-swallowed-visibility`

## Options

The rule is opt-in. It is not part of `configs.recommended` or
`configs.strict`. Scope it with the flat-config `files` glob. There is no
built-in spec path.

`methods` replaces the default list `isVisible`, `isHidden`, `isEnabled`, and
`isChecked`. An empty list matches nothing. `message` replaces the report
text. A named handler is still not resolved when `methods` includes the call.

```js
{
  files: ["**/*.spec.ts"],
  rules: {
    "no-mistakes/playwright-no-swallowed-visibility": [
      "error",
      {
        methods: ["isVisible", "isHidden", "isEnabled", "isChecked"],
      },
    ],
  },
}
```

## Fix

Seed the state the test needs, then assert it:

```ts
await expect(locator).toBeVisible();
await expect(locator).toBeHidden();
```

## Suppression

```ts
// no-mistakes-disable-next-line playwright-no-swallowed-visibility -- visibility is seeded by the previous step
await locator.isVisible().catch(() => false);
```

`no-mistakes-disable-line` and `no-mistakes-disable-file` suppress this rule
the same way. A directive for another rule does not.
