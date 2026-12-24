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
value that can be shared, also in a nested callback. A hook that assigns a new
array, `Map` or `Set` no longer hides it.

`playwright-assertion-timeout-cap`, which is in the strict preset, reads a timeout
from a `const` of the file and from arithmetic such as `60 * SECOND`, and checks the
timeout of `expect.configure`.

### Fixes

No preset turns on `postgres-no-unbounded-query-fanout`. Where it is on, its findings change:

- New: a mapped query batch that is stored in a `const` before `Promise.all` waits for it.
  A batch in a `let` and one that is changed before the wait stay unreported.
- New: a mapped query batch that is spread into the array of `Promise.all`, as in
  `Promise.all([first, ...ids.map((id) => query(sql))])`.
- Gone: a query inside a function that is passed to an unknown call, such as
  `limit(() => query(sql))`, because that call can be a limiter. This includes wrappers that
  do not limit, such as `withRetry(() => query(sql))`. List the names of transaction wrappers in
  `transactionCallbackNames` to keep them reported. A listed name counts for a function of any
  module or of the same file and for a method such as `this.db.inTransaction(fn, options)`.
