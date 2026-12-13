# `no-mistakes/playwright-no-hoisted-unique-token`

## Options

```js
{
  "no-mistakes/playwright-no-hoisted-unique-token": [
    "error",
    { tokenFactories: ["randomSuffix"] },
  ],
}
```

- `tokenFactories` lists unique-token factory call names to track (for
  example `["randomSuffix"]`). It has no default, so the rule is inert until
  a project configures its own factory names.
- `unanalyzable` is `finding` or `ignore`. It defaults to `finding`. A
  `beforeAll` whose receiver is a dynamic member of `@playwright/test` reports
  `unanalyzable` when that callback reads a tracked token created outside the callback. A token created inside the callback is not that read. A write of the
  token is not a read, and a callback inside
  `test.beforeAll.apply(test, [(() => {}) as any] as const)` is still inside
  that hook.

## Fix

Move the token-factory call to the first statement inside the `beforeAll`
callback so a re-entry mints a fresh value instead of reusing the hoisted one.

## Suppression

```ts
test.beforeAll(async () => {
  // eslint-disable-next-line no-mistakes/playwright-no-hoisted-unique-token -- beforeAll only reads this token, a separate afterEach resets the fixture it names
  await createPost({ slug: `post-${suffix}` });
});
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
