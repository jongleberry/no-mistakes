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
