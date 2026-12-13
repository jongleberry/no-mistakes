# `no-mistakes/playwright-no-raw-scroll-pagination`

## Options

```js
{
  "no-mistakes/playwright-no-raw-scroll-pagination": [
    "error",
    {
      sentinelLocatorNames: ["sentinel"],
      sentinelTestIds: ["load-more"],
      scrollHelper: "scrollToLoadMore",
    },
  ],
}
```

- `cursorParams` lists pagination query-param names to look for in the first
  argument of a `waitForRequest` or `waitForResponse` call. It defaults to
  `["after", "cursor"]`.
- `scrollHelper` names the project's repeated-scroll helper, interpolated
  into the report message. It defaults to `""`, which uses a generic hint
  instead.
- `sentinelLocatorNames` lists exact identifier names reserved for pagination
  sentinel locators in the configured files. The name matches globals,
  imported or destructured bindings, and local bindings initialized by a call
  expression (a locator builder or a factory helper); same-named object
  literals and shadowing parameters stay clean.
- `sentinelTestIds` lists exact IDs in `getByTestId(...)` or in a single
  `[data-testid="..."]` selector passed to `locator(...)`.
  Use a string literal or a template literal without substitutions. Both
  sentinel lists default to empty.

## Fix

Replace the one-shot scroll with a helper that scrolls until the paginated
request fires. Start the request wait before scrolling, as in the allowed
`scrollToLoadMore` example.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/playwright-no-raw-scroll-pagination -- this scroll never races the paginated request in this test
// no-mistakes-disable-next-line playwright-no-raw-scroll-pagination -- this scroll never races the paginated request in this test
// no-mistakes-disable-line playwright-no-raw-scroll-pagination -- this scroll never races the paginated request in this test
// no-mistakes-disable-file playwright-no-raw-scroll-pagination -- this scroll never races the paginated request in this test
await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
```

```ts
// eslint-disable-next-line no-mistakes/playwright-no-raw-scroll-pagination -- this test inspects the sentinel itself
// no-mistakes-disable-next-line playwright-no-raw-scroll-pagination -- this test inspects the sentinel itself
// no-mistakes-disable-line playwright-no-raw-scroll-pagination -- this test inspects the sentinel itself
// no-mistakes-disable-file playwright-no-raw-scroll-pagination -- this test inspects the sentinel itself
await sentinel.scrollIntoViewIfNeeded();
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
