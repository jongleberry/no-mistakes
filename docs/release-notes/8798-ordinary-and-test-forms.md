---
section: checks
---

### Ten rules judge ordinary forms that they skipped

- [`require-storybook-stories`](../rules/require-storybook-stories.md), two forms
  that were passed over:
  - An export made by a custom wrapper, such as
    `export const Account = withSession(AccountView)`, needs a story when the
    wrapper's code in this repository returns a component. A library wrapper around
    a component is `unanalyzable`, which fails by default. Add a story, or list the
    component in `allowComponents`.
  - `requiredProps` without `include` or an export-kind option selected nothing. It
    now selects every React export whose source has the prop.
- [`playwright-unique-test-ids`](../rules/playwright-unique-test-ids.md) and
  [`playwright-unique-html-ids`](../rules/playwright-unique-html-ids.md) give an
  advisory when a selector root holds no source file, such as the default `app` in a
  repository with its components in `src`. It never fails the check. Set
  `tests.playwright.selectorRoots`.
- [`vitest-project-mapping`](../rules/vitest-project-mapping.md) reports each
  selected test when no Vitest project is configured. When an unread
  `vite.config.*` or nested `vitest.config.*` could hold the projects, the check is
  incomplete and names the file. List it in `tests.vitest.configs`.
- [`vitest-test-correspondence`](../rules/vitest-test-correspondence.md), two forms:
  - `invoice.test.ts` next to `index.ts` needs an `invoice.ts`. Any `index.*` in the
    folder counted before. Rename a test of the whole folder to
    `index.<variant>.test.ts`, or move it under `testsDir`.
  - `scopes: [src/]` and `scopes: [./src]` select the same files as `src`. They
    selected nothing before.
- [`finite-set-consistency`](../rules/finite-set-consistency.md) reads every
  TypeScript set from the syntax tree, and SQL enums by quoted or qualified
  name:
  - An imported name, a spread, a computed key or another value that the
    declaration does not spell out makes the set `unanalyzable`. It was left out
    without a word before, so a wrong inventory could pass, or the comparison
    named the wrong value. The default `unanalyzable: report` fails `check`;
    `advise` only shows it.
  - A TypeScript declaration that does not exist is also `unanalyzable` instead
    of an empty set, and its `minSize` finding goes away. With
    `unanalyzable: ignore` nothing is reported for it. A missing SQL enum is
    still an empty set, so keep `minSize: 1` there.
  - An object inside a helper call, such as `defineRoutes({ … })`, was read
    before, whatever the helper does with it. It is still read when the helper
    is in the same file and only returns its argument. The result of an imported
    or library helper, such as `z.object({ … })`, is now `unanalyzable`: put the
    object in its own `const` and point `target` at that. An array in a helper
    call was not read before; it now follows the same rule.
  - A union with an open part, such as `"open" | (string & {})`, a chained call,
    such as `[…].sort()`, and a conditional are now `unanalyzable`. Their quoted
    text was collected before.
  - A set in a file that is not TypeScript or JavaScript, such as `.vue`, was
    read as text before and is now `unanalyzable`. Move the declaration to a
    `.ts` file. A configured file that does not parse, which includes a `.js`
    file with JSX, now makes the check incomplete.
  - `Object.freeze(…)`, shorthand keys and `CREATE TYPE billing."Status"` are
    now read, so false findings about their values go away.
  - Escapes such as `\n` and `\u0052` in a call argument are now decoded.

  The [saved examples](../../test-cases/rules/finite-set-consistency/forms) show the
  forms that are read, the helper calls, and the members that are `unanalyzable`.
- [`forbidden-calls`](../rules/forbidden-calls.md) with a `global` target now also
  reports the call through `window`, `globalThis`, `self` or `global`, such as
  `window.setTimeout()`. A local variable with one of these names stays quiet.
  See the
  [saved example](../../test-cases/rules/forbidden-calls/global-objects).
- [`nextjs-redirect-destinations`](../rules/nextjs-redirect-destinations.md)
  reports every redirect or rewrite to a missing page. Before, only one line was
  reported when several had the same destination, so a line directive there hid
  them all.
- [`markdown-link-display-text`](../rules/markdown-link-display-text.md) now checks
  links in list items that are indented by four or more columns.
- [`markdown-child-links`](../rules/markdown-child-links.md) now requires a link to
  a parent that also matches `children`, except the topmost one. Add the link,
  or leave the nested index out of `children`. A link to the folder, such as
  `[API](api/)`, counts as a link to its index. See the
  [saved example](../../test-cases/rules/markdown-child-links/fixture/folder-links-pass).
