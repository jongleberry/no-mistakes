---
section: checks
---

### `postgres-lock-inventory` follows a transaction through a spread

A transaction in an options object is now followed through a spread
(`{ ...options, notify: false }`), through a copy of such an object, and through
a property that holds it (`{ queryOptions: options }`). Such a call no longer
leaves a gap when the helper behind it can be read.

A `check` that passed can now exit 1:

- [`postgres-lock-inventory`](../rules/postgres-lock-inventory.md) can list a
  lock that a helper takes behind one of these forms.
- It can also list a lock or a gap behind a plain `run(id, options)`, where the
  options object is a variable. It missed these before without a message: in a
  closure, or when `executorOptionProperties` does not name the property. A
  function that cannot be read, also a logger in `logger.info("x", options)`,
  is then a gap.
- SQL run through a field of a local object, such as `options.query(sql)` or
  `context.tx.query(sql)`, is now a gap.
- [`postgres-lock-written-rows-only`](../rules/postgres-lock-written-rows-only.md)
  reads the spread in a query's own options, also in an imported helper. A write
  through it counts, and a lock whose rows that transaction does not write is
  reported.

Record a reviewed lock in the baseline, or pass the transaction to a function
that the rule can read. The
[saved example](../../test-cases/rules/postgres-lock-inventory/fixture/spread-options/src/locks.ts)
shows the forms.
