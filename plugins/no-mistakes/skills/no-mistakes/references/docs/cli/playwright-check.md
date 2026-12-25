# `no-mistakes playwright check`

Check Playwright route and selector coverage.

A route, selector or fetch reached only by possible test files has
`covered: false` and lists those files in `possibleTests`. The summary counts
that row as uncovered. Confirmed files stay in `tests` and `testsDetail`.

A selector row has `uncertain: true` when a call, a computed key or a later
write decides whether the element gets the value. With
`--assert-unique-test-ids` or `--assert-unique-html-ids`, such values that may
repeat another are listed in `possibleDuplicateSelectors` and do not fail the
command.

```sh
no-mistakes playwright check --root . --json
```

Use this when an agent changes pages, selectors, or tests and needs project-wide
coverage validation.

Configured selector wrappers satisfy coverage when their declared argument is
a supported test-ID literal. Wrapper declarations live under
`tests.playwright.selectors.wrappers` and identify the imported module, export,
and zero-based argument index. Helper calls without a declaration remain hints
and do not create coverage.

For `page.goto` and `page.waitForURL`, URL templates fold same-file `const`
bindings initialized with a string literal or an expression-free template:
`const slug = 'post'; await page.goto(`/blog/${slug}`)` covers `/blog/post`.
Every interpolation must resolve to such a binding. Parameters, imports,
`let`/`var`, non-string initializers, writes, and reads before initialization
retain the unresolved template, preserving dynamic-route matching.

`browserSettingWarnings` in the JSON report, and `Warning:` lines in the text
output, name a `baseURL` or `testIdAttribute` that cannot be read statically and
cost a match. They do not change the exit code. There is one entry for each
config line. It shows one lost match and names every other affected spec.

- `baseURL`: a spec opens an absolute URL that matches nothing, its path is a
  known route, and its origin can be the app: a local host (`localhost`, a name
  without a dot, a private address, `.test`, `.local`, `.internal`) or an origin
  that the unread expression spells out, such as `?? "https://shop.example.com"`,
  or that the root `use` names.
  Use a literal value, or open the path without the origin: `page.goto("/cart")`
  needs no `baseURL`. Any other origin counts as another site and never warns.
- `testIdAttribute`: a `getByTestId` call matches no selector in the app. Use a
  literal value, or set `tests.playwright.testIdAttribute` in
  `.no-mistakes.yml`. `selectors.testIds` (`data-testid` and `data-pw` by default)
  lists the attributes to try, so a call that matches one of them never warns.
  With `--app`, nothing is reported for the attribute, because the selector can be
  in another app. Use `--project` with `tests.playwright.apps` to check one app with
  only its own specs.

`playwright check` reads only the URLs in the spec file, so an absolute URL that a
page object opens gives no warning here. `no-mistakes tests plan playwright` does
[report it](tests-plan.md#backend-changes-in-playwright-plans).

Shared Playwright options are documented in [`playwright`](playwright.md).

Node API: `playwrightCheck(options)`.

Optional [integration route coverage sources](../configuration/integration-route-coverage.md)
retain the registered Vitest entry, declaration module, and framework provenance
in route coverage details. Configuration omitted preserves existing behavior.
