<!-- cspell:ignore hget -->
# `query-reached-per-item`

## Why and when

Enable this rule when repeated single-item queries should be replaced with a
batch helper or folded into a parent query. Parallel promises can still make
one round trip per item; transaction-client calls can execute serially even
when the caller uses `Promise.all`.

## What it catches

The report follows calls from loops and collection callbacks through helpers
to a query or other configured effect. A batch operation can serve the whole
collection in one round trip. Mapping a single-item helper across that same
collection still makes a separate request for each item, even if the caller
awaits all the promises together.

A whole-chunk read can map each row to a label. Both `row.active ? "yes" : "no"`
and an equivalent `if/else` with two direct returns preserve that relationship.
Returning the same label on both paths or reading the outer loop's indexed
row loses it. A captured mutable array can also change before a callback runs,
and two settings paths initialized from the same object can change together.
In either case the rule reports the read when it cannot prove a stable batch.

Reading a scalar from a chunk keeps the batch intact. Mutating the chunk
through an array or object alias invalidates the proof for later reads on
that path. Passing a single indexed item alongside a batch still counts.

A loop can also run a query in a destructured parameter default. For
`function load({ page = query() })`, both `load({})` and
`load({ page: undefined })` run the initializer. Supplying a page skips it.

A literal condition selects one callback arm. `false ? save : clean` is
`clean`, and an unknown condition keeps both arms. Assigning
`Promise.resolve` changes an awaited `Promise.resolve(callback)` only after
that assignment has run. A write inside a function that startup does not
call, or a write after a top-level await that an earlier sibling has already
finished, leaves that earlier initializer unchanged. When the awaited
callback is still unproven, the finding stays.

A per-item call can pick its function by a computed key, as in
`loaders[kind](id)` or `const load = loaders[kind]; await load(id)`. It may run
any member of the table, so each member is judged. A table of formatters that
reach no sink is not reported. A table with one member that queries is reported
as reaching that sink.

```ts
const labels = { price: (row) => `$${row.value}`, name: (row) => row.value };
rows.map((row) => labels[row.kind](row)); // not reported

const loaders = { user: (id) => read(id), team: (id) => read(id) };
ids.map((id) => loaders[kind](id)); // reported: reaches read
```

A table passed as a parameter, built with a spread, or changed after it is
declared does not show what it can run. That call follows the `unanalyzable`
policy.

Only a computed call written inside the loop or callback is judged. A helper
that runs `loaders[kind](id)` and is itself called once per item is a known
limit, and so is a function that fills a table it is handed.

A loop can reach a query through an override on a constructed subclass or
through a direct call to a base method with `super`. A new finding can
therefore expose an existing round trip even when the loop itself is unchanged.

A capped cursor loop can require the previous page’s continuation value
before reading the next page. The optional exemption covers proven sequential
page reads. Queries made for individual rows on each page still count.

TypeScript and JavaScript use the shared call graph. Additional language
frontends can trace supported loop and callback forms under their configured
test roots. Those frontends match explicit effect targets, so their findings
depend on the language and target definitions in scope.

## Valid example

```ts
// src/users.ts
import { read } from '@data-stores/psql';
async function readMany(ids: readonly string[]) {
  return read(ids);
}
const ids = ['alice', 'bob'];
const users = await readMany(ids);
```

The helper makes one batch call rather than one call per item.

## Counterexample

```ts
// src/users.ts
import { read } from '@data-stores/psql';
async function getUser(id: string) {
  return read(id);
}
const ids = ['alice', 'bob'];
const users = await Promise.all(ids.map((id) => getUser(id)));
```

The report traces the callback's `getUser` call to the configured `read` sink.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/query-reached-per-item.md)
