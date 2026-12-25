# Changelog

## Unreleased

### Breaking changes

`react-no-use-promise-resolve`, `react-no-nullish-react-node`,
`nextjs-no-manual-script-tags`, and `server-require-nullable-fetch-wrapper`
now report `unanalyzable` when a binding cannot be traced. Set
`unanalyzable: "ignore"` on that rule to restore the previous silence.

`react-no-nullish-react-node`, which is in the recommended preset, reports a
nullish check on a `ReactNode` prop in more places:

- a component typed with `FC<Props>` or `FunctionComponent<Props>`, and a function
  passed to `memo<Props>` or `forwardRef<Ref, Props>`;
- a parameter, annotated variable or `as` assertion typed with `Readonly`,
  `Partial`, `Required` or `PropsWithChildren`, and an interface that extends one.

`children` in `PropsWithChildren<ImportedProps>` is reported too. That is wrong
when the imported type declares its own narrower `children`, such as
`children?: string`, because the rule reads one file. Disable the rule on that line.

`test-no-shared-state`, which is in the strict preset, reports a mutating call, such
as `list.push(1)` or `map.set(key, value)`, when the same test assigns the variable a
value that can be shared before that call, also in a nested callback or later in the
same loop, or when the call stands in a helper. An assignment that can only run after
the call, such as `list.push(1); list = shared`, stays quiet when the hook assigns a
new value, such as `[]` or `new Cart()`.

`test-no-shared-state` also reads the tests in a suite passed by name, as in
`describe("cart", cartSuite)`, which it skipped before. A test there that changes a
module variable is reported when no hook resets the variable, or when the suite is
concurrent.

In `test-no-shared-state`, a reset in each suite that uses a variable now counts, also
for inline suites. `list = shared` in a test is then quiet, and a later `list.push(1)`
in that test is reported instead, because it changes the shared array. A suppression on
the assignment must move to the call.

`playwright-assertion-timeout-cap`, which is in the strict preset, reads a timeout
from a `const` of the file and from arithmetic such as `60 * SECOND`, and checks the
timeout of `expect.configure`.

### Fixes

Four rules that no preset turns on read forms that they passed over, so an upgrade
can report new findings:

- `playwright-require-exported-component-attribute` judges a component that is
  passed by name to `memo`, as in `export default memo(Toolbar)` or
  `export const MemoCard = memo(Card)`.
- `playwright-assert-after-navigation` and `playwright-require-interaction` read the
  block of `await expect(async () => { ... }).toPass()`. A navigation is reported when
  neither the block nor the code after it has the assertion or the user action. A
  finding goes away when the block has it.
- `playwright-require-interaction` accepts an awaited `hover()`, `clear()` or
  `setChecked()` as a user action, unless it has `trial: true`. A test with one of them
  is no longer reported.
- `playwright-assert-after-navigation` and `playwright-require-interaction` read a test
  that calls `clear()`, and one with an action whose options have a spread, such as
  `click({ ...slow })`. They skipped such a test before, so a navigation without an
  assertion can be reported there.
- `pagination-no-exact-limit-has-next` with `rowProperties` reads
  `const { rows } = await query()` like `result.rows`.

`postgres-no-unbounded-query-fanout`, which no preset turns on, changes in two ways:

- New findings: a `.map` call that is spread into the array, as in
  `Promise.all([first, ...ids.map((id) => query(sql, [id]))])`, is reported like
  one passed directly. So is one that is stored in a `const` before
  `Promise.all(tasks)`. A batch in a `let` and one that is changed before the wait
  stay unreported.
- Findings that go away: a query inside a function that is handed to a call that
  can be a limiter, such as `limit(() => query(sql))` or `queue.add(() => query(sql))`.
  This includes wrappers of another file that have no limit, such as
  `retry(() => query(sql))`, and most methods, such as `this.timed(() => query(sql))`.
  Add transaction wrappers to `transactionCallbackNames` to keep their findings.
