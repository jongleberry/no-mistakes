# `dynamodb-access-safety`

Detects unsafe, unbounded, or schema-invalid DynamoDB SDK access patterns in
Rust, Go, C#, Swift, Python and TypeScript without making live AWS calls.

C# and Swift reads share these checks. A local AmazonDynamoDBClient calling ScanAsync or a DynamoDBClient calling scan reads across partitions. A Query with a partition-key equality and a limit avoids that scan. Async page loops with early exits do not prove complete traversal.

Go SDK v2 reads use the same table and index checks. A direct scan on a
local SDK client is evidence. A method called `Scan` on an unrelated client
is insufficient. An untraced receiver or input can make a read,
write, batch or transaction unanalyzable. For example, passing a prebuilt
request to a DynamoDB client's `PutItem` hides the table and item. A local
cache's `PutItem` method alone gives no evidence of a DynamoDB write.

Python `boto3` low-level clients, sessions, paginators, and `Table` resources
use the same table, index, key-condition, tenant/TTL, batch, transaction, and
pagination checks. Proven `Key("...")` expressions are aliased without
colliding with caller `ExpressionAttributeNames` and evaluated against the
configured schema, including hyphenated and reserved attribute names.
Unfiltered paginators with a statically known positive integer
`PaginationConfig.MaxItems` are treated as capped, while zero, negative,
dynamic, `Select="COUNT"`/dynamic `Select`, or filtered (`FilterExpression`,
`ScanFilter`, `QueryFilter`) paginators remain unbounded. Dynamic `**kwargs` calls,
dynamic `get_paginator` names, untraced receivers using DynamoDB keyword
arguments, and receivers conditionally rebound across branches are reported as
unanalyzable.

A Python loop such as `while "LastEvaluatedKey" in page` can read every
page when it replaces `page` with a scan or query using
`ExclusiveStartKey=page["LastEvaluatedKey"]`. Skipping an invalid item with
`continue` in a per-item exception handler or breaking out of an item loop
still leaves pagination uncapped. A loop's `else` runs outside that loop,
so a `break` there can stop pagination. The page loop's own `else` runs
after traversal. Processing items before or after a top-level `try` or
`with` around the request still reads every page. For example, moving
`items.extend(page["Items"])` below a `try` that only re-raises errors
does not limit the scan.

The cursor check stays quiet when it cannot establish unconditional
continuation. Examples include a counter in the condition, an explicit
`Limit`, a guarded request, a page-loop jump, a return, an assertion,
an explicit raise, or a write to the response, including in an exception
handler. A handler that only re-raises preserves the original error.
The check also skips pattern matching, requests nested under multiple
wrappers, and requests wrapped in a `try`
with `else` or `finally`. It examines direct syntax and cannot infer
arbitrary side effects or exceptions in called functions.

Go SDK v2 writes, batches and transactions use inline request literals.
Both Go and Python distinguish resending an entire batch from passing only
`UnprocessedKeys` (get) or `UnprocessedItems` (write) into the next request.
For example, a counted loop that replaces the request with the returned subset
and sleeps before retrying can still silently lose the last subset. Returning
success after the last attempt drops those entries. Returning the remaining
entries instead lets the caller recover them. A positive exponential delay
such as `2 ** attempt` can include nonnegative jitter. A branch that can continue
before the delay prevents that proof.

A caller can return the response after an error guard. When leftovers
are nonempty, surface a failure (raise, panic or return an error), return
the leftovers or retry them. When a bounded retry sits inside an outer
chunking loop, reaching the next iteration or executing `continue` with
leftovers still drops them when the next iteration unconditionally replaces
the pending variable; combine the request lists per table into the next
chunk, or append or extend the leftover values themselves into a list declared
outside the outer loop (logging or counting
`len(pending)` does not save them), return them, fail, or `break` into a
continuation that returns or fails. A plain `=` to a variable declared outside
the chunk loop loses the earlier leftovers only when all four hold: the value
is only the leftovers (the pending value, a field of it, or a plain copy); the
variable is mentioned nowhere else in the outer loop, header or body; the path
goes on to the next chunk; and no condition tests the variable after the loop.
Every other assignment counts as saving them. One known limit follows from
this: `if first is None: first = pending` with an `else` branch that only logs
is not reported as an overwrite. Leftovers rebuilt through temporary variables
still count as carried. Carrying leftovers into the next chunk preserves them
across iterations as long as they are handled after the loop.

Request maps are keyed by table name, so a map or dict merge such as
`{**pending, **chunk}` replaces the old requests of a table that both hold.
Combine the lists per table instead:

<!-- cspell:ignore setdefault -->

```python
for table, requests in chunk.items():
    pending.setdefault(table, []).extend(requests)
```

A batch holds at most 25 writes (`BatchWriteItem`) or 100 keys
(`BatchGetItem`), so split a combined request that is larger. The rule counts a
merge as carried only because it cannot compare table names. It is a known
limit that a merge which overwrites the same table is not reported.

A break, continue, bare return or return of
nil or None alone drops the work. When the pending set is empty, breaking
or returning safely ends the retry loop. An unused result is a
discard. Passing the result to an opaque helper leaves its handling unproven.
A limit supplied at runtime can be valid even when the checker cannot prove
its value. Indexed chunks can differ between iterations.

Go transaction comparisons retain the types of literal string, number
and readable binary values. A string `"1"` and a number `1` identify
different targets.

Go can check inline keys and items for a configured tenant attribute
and writes for a configured TTL attribute. An imported type or a struct
with promoted methods could be a DynamoDB client. The Go check can rule
out a receiver when it traces the type to a concrete same-file struct
without embedded fields.

### Batch retry loops

A TypeScript or Rust batch loop has a limit when it counts its tries, whatever
the counter is called. Without a wait the tries follow each other at once, which
adds load to a table that is already throttling:

```ts
let n = 0;
do {
  const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
  items = r.UnprocessedItems;
  n++;
} while (items && n < 5);
return items;
```

This loop is an immediate retry. With a wait between the tries it is not
reported. Without `n < 5` it is a retry loop without an upper bound. So is a loop
that writes its own limit, for page loops too: with `total = n + 1` in the body,
`n < total` never stops it. A write in a callback or by a pattern counts, such as
`rows.forEach(() => total++)` or `[total] = next`. The callback's own parameters
and variables do not, even when they have the name of the counter or the limit.
In Rust, a write inside an inner `loop { .. }` counts too, and so does lending the
name with `&mut total`, because whoever gets it may write it.

A callback may also rebuild the request, as in
`left.forEach(([table, rows]) => { items[table] = rows; })`. The rule cannot tell
what the next try sends, so it does not report a full batch retry there. The same
holds for a Rust request that an inner `loop` writes or that is lent with
`&mut items`.

A write in a block that leaves the loop does not count, because no further try
sees it. This loop still sends the full batch each time, and is reported:

```rust
for _ in 0..5 {
    let r = client.batch_write_item().set_request_items(items.clone()).send().await?;
    if r.unprocessed_items().is_none() {
        written.append(&mut items);
        break;
    }
    tokio::time::sleep(pause).await;
}
```

So is a loop with `for item in &mut items { .. }`, which takes nothing off the list.

### Batch outcomes and receiver origins

The saved `native-outcomes/exits.{go,py,js}` examples iterate over independent batches. Each branch runs with nonempty leftovers. “Discard” means a finding, “handled” means the caller gets the data or a failure, and “unproven” means the checker cannot verify handling. The TypeScript column records the current adapter's output on JavaScript. “Quiet” means no diagnostic even though handling is unclear or the items are lost.

| Branch action | Go | Python | TypeScript |
| --- | --- | --- | --- |
| Break | Discard | Discard | Quiet |
| Continue | Discard | Discard | Quiet |
| Bare return | Discard | Discard | Discard |
| Return nil, None or null | Discard | Discard | Quiet |
| Return an explicit error | Handled | Handled | Handled |
| Return leftovers | Handled | Handled | Handled |
| Raise or throw | See panic | Handled | Handled |
| Panic | Handled | See raise | See throw |
| Log only | Unproven | Unproven | Quiet |
| Call a callback | Unproven | Unproven | Quiet |
| Return an opaque helper result | Unproven | Unproven | Quiet |

In `native-outcomes/receivers.{go,py,js}` each call has DynamoDB evidence but no traceable client construction. “Unknown” means an `unanalyzable` report. Inheritance models embedding and structural types model interfaces where appropriate.

| Receiver origin | Go | Python | TypeScript |
| --- | --- | --- | --- |
| Parameter | Unknown | Unknown | Unknown |
| Field | Unknown | Unknown | Unknown |
| Embedded or inherited | Unknown | Unknown | Unknown |
| Interface or protocol | Unknown | Unknown | Unknown |
| Imported type | Unknown | Unknown | Unknown |
| Alias of unknown client | Unknown | Unknown | Unknown |
| Factory result | Unknown | Unknown | Unknown |

## Why and when

Unbounded scans, unconstrained queries, dropped continuation tokens, discarded
unprocessed batch items, and non-unique transaction items cause latency spikes,
silent data loss, throttling, and runaway read costs in production. Enable this
opt-in rule on services and workers that use `@aws-sdk/client-dynamodb`,
`@aws-sdk/lib-dynamodb`, or `aws-sdk-dynamodb`.

## What it catches

- Application `Scan` and scan paginator calls outside configured `allowScans` exceptions.
- Unbounded paginator collections and cursor loops without an iteration cap or `Limit`. In TypeScript and Rust, a counter of any name is a cap when every pass increments it and the loop compares it with a limit that the loop does not write.
- `LastEvaluatedKey` dropped on multi-item `Query`/`Scan` reads that omit an explicit single-page `Limit: 1` contract.
- `ConsistentRead: true` on a Global Secondary Index, undeclared index names, and invalid `KeyConditionExpression` attributes when `schemaPath` or inline `schema` is provided.
- Duplicate `(TableName, Key)` targets inside one `TransactWriteItems` or `TransactGetItems` call, and statically provable batches exceeding DynamoDB limits (`BatchGetItem` > 100, `BatchWriteItem` > 25, `Transact*` > 100).
- Discarded `UnprocessedKeys`/`UnprocessedItems`, full-batch retries, and unbounded retry loops.
- Missing configured `tenantKey` or `ttl` attributes on statically resolved items/keys.
  A Rust builder that gets an attribute on one path only can write the item without it.
- Optional advisories (or errors under `warnings: report`) for per-row reads in loops, post-read `.filter()` / `FilterExpression` without a sort-key narrowing condition, immediate retries without backoff, and constant hot partition keys.

A filter runs after DynamoDB reads the items, so it does not reduce what a
read costs. The post-read advisory therefore covers a `FilterExpression` built
elsewhere, such as a variable, a parameter or a function result. Only a value
that is provably absent is ignored, so a parameter counts even when a caller may
leave it out. In TypeScript and Python, a variable that starts empty also counts
in a nested function when it is assigned after that function: the function may
run later. In TypeScript the same holds for an emptied `input.FilterExpression`
that another function or the next round of a loop sets. Assigning only `undefined`,
`null` or `None` again does not count.

A Python generator expression counts as code that runs later, but not where a
call or a `for` loop takes it directly, as in `list(... for key in keys)`: it
runs at once there in most code.

An optional filter is usually added on one path only, and that path pays the
same read cost. In TypeScript the advisory therefore follows a conditional
spread (`...(filter && { FilterExpression: filter })`) and an assignment inside
a branch (`if (filter) input.FilterExpression = filter`). In Rust it follows a
builder that a `match` or an `if ... else` returns as its value. A sort-key
condition added together with the filter still narrows the read, so that query
stays quiet. A spread of an object whose keys are unknown, such as
`...(on && extra)`, could replace any field and proves nothing either way.

On TypeScript reads, inspecting or logging a continuation key still leaves
the items unpaginated. A returned continuation key or a cursor carried into
the next request provides evidence that the result can be continued.

A local query helper can receive the key from its own previous page.
For example, after `const { Items, LastEvaluatedKey } = await page(10)`,
`page(10, LastEvaluatedKey)` might use that key as `ExclusiveStartKey`.
The rule reports uncertainty for the earlier page because the helper could
also ignore its argument. This includes options objects such as
`page({ size: 10, key: res.LastEvaluatedKey })`. Loops that store `LastEvaluatedKey` in a local variable or non-escaping local
object property — including reusing the response variable (`r = await page(r.LastEvaluatedKey)`),
`do { ... } while (key)`, `while (true) { ... if (!r.LastEvaluatedKey) break; key = r.LastEvaluatedKey; }`,
capped loops that return the remaining key on exit (including when reusing the response variable, `return { all, next: r.LastEvaluatedKey }`),
and async generators — also report uncertainty instead of claiming the key was
dropped, while direct SDK loops continue to report `unbounded-paginator`.
Testing the whole response without handing it to other code (`while (r && r.LastEvaluatedKey)`,
`if (!r) break`, `r ? r.LastEvaluatedKey : undefined`) does not count as an
escape. Passing the whole response to another function (`handle(r)`) counts as
an escape because the callee may mutate or drop the key, so it stays reported.
A paging loop that passes the key on and returns early with the item it was
looking for (`for (const i of r.Items) if (i.id === id) return i;`,
`const hit = r.Items?.find(...); if (hit) return hit;`) is accepted (reporting
uncertainty for local helpers), whereas stopping early to return a partial
list, or a count or flag built from the partial list, without the remaining key
still reports `dropped-continuation-token`. An earlier `if (early) return res.Items`,
breaking before the next call, assigning the key without passing it, passing it
only on some iterations, or exiting a capped loop without returning the
remaining key still drops the key on that path. Logging the final key alone
still drops it.

API code rarely returns the key as it is, so the key counts as returned when
the returned value is built from it: encoded, inside an object or array, or
passed to the function whose result is returned. The value must hold the key
whenever there is one, so a condition on the key itself is fine and a condition
on anything else is not. For example,
`cursor: res.LastEvaluatedKey ? encode(res.LastEvaluatedKey) : undefined`
lets the caller continue. `Boolean(key)`, `!!key` and comparisons only say that
there is more, so the finding stays.

A returned call or `new` that receives the key counts too, such as
`return Response.json({ items: res.Items, cursor: res.LastEvaluatedKey })`.
The check does not read what the called function does with the key, so one that
discards it is not reported. It also does not look inside a function that
receives the whole response, such as `cursorOf(res)`, or follow the key through
`{ ...res, Items: mapped }`; both are reported.

Only a `const` counts as a name for a value that holds the key. A `let` or `var`
is reported, except in `let next; if (key) next = encode(key);` with the return
right after, when the returned object holds nothing but `next`, `res.Items` and
literals. A `const` object stops counting when one of its members is assigned
or deleted directly. A change made through a helper, an alias,
`Reflect.deleteProperty` or `pop()` is not seen, so the object still counts.

Four rare forms are judged wrongly. This one loses the key and is not reported:
a spread that adds the key, followed by a property of the same name
(`...(key && { next: key }), next: undefined`). These return the key and are
still reported:

- `const next = encode([first.LastEvaluatedKey, second.LastEvaluatedKey])`.
  Written directly in the returned value, it is accepted.
- `let next; if (res?.LastEvaluatedKey) next = encode(res.LastEvaluatedKey);`.
  Test the key without `?.`.
- `encode(res.LastEvaluatedKey)` when a branch declares `var res` again with the
  response of another query. The key itself is accepted there.

A recognized command alone cannot establish a DynamoDB operation. For example,
`logger.send(new ScanCommand(input))` produces an unresolved diagnostic, while
the same call on a DynamoDB client still counts as a scan. Same-file factories
(including `async` factories when awaited and branching lazy-init factories
that return a proven client on every path), non-escaping lazy `let`/`var`
singletons, `const` `Map` or object/`Record` caches (including `get`/`has`/`set`,
`??=`, `||=`, and cached `Promise` values when awaited), and private static or
instance class fields (`#field` / `private`) resolve back to SDK clients and
configured `customWrappers` when every write in the file stores a proven client
and lookups are guarded, non-null asserted, or optionally chained. A joined,
coalesced, or replaced value (`??`, `||`, `??=`, `||=`, property assignment)
keeps wrapper provenance only when every possible value shares the same
wrapper, and `??=` / `||=` retain the existing value as a possibility.
Non-awaited promises, exported, escaped, polluted, public-field, recursive,
generator, or unguarded receivers stay unresolved so they are never treated as
safe. Unknown `Map`s (`new Map(entries)`, `new Map([...entries])`,
`Object.entries(...)`, `.entries()`) and pass-through factories (`c => c`)
stay unresolved only when the code gives evidence they hold clients (a client
type, alias, cast, or `typeof`; client entries; or another client use such as
`.send(new GetItemCommand(...))`, `DocumentClient.from(...)`, `paginate*`,
`instanceof`, or a client-typed helper parameter). Ordinary `new Map(rows)`
and generic pass-through calls with `.get`, `.update`, `.query`, or unrelated
objects stay quiet. Local re-exports and cross-file factories can still hide
SDK bindings; the rule reports recognizable sends it cannot trace, including
Rust builder chains with an unknown receiver.

A shared Rust client usually lives in a static. The declared type of a
same-file `LazyLock<Client>`, `OnceLock<Client>`, `OnceCell<Client>` or
`&'static Client` static, or the return type of a same-file accessor function,
already says that the value is an `aws_sdk_dynamodb` client, so those calls are
judged like any other. A cell counts only where the code takes the client out
of it. A type that is merely named `Client`, a local that hides the static, a
macro-generated static and every other way of reaching the value stay
unresolved.

A function that makes a DynamoDB call is judged where the call is written. A
caller in the same file is not asked again for the table, key or item, which it
does not supply. It is still judged for what calling adds, such as a scan or a
read repeated in a loop.

A dynamic table, item, key, index or query condition can prevent a configured
tenant, TTL or schema check. The rule identifies the missing evidence so that
an unchecked request is distinguishable from one that passed. A known table
outside the configured policy stays outside that check.

## Valid example

```ts
import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function getLatestOrder(pk: string) {
  const res = await client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      Limit: 1,
    }),
  );
  return res.Items?.[0] ?? null;
}
```

## Counterexample

```ts
import { DynamoDBClient, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function listAllOrders() {
  return client.send(new ScanCommand({ TableName: "orders" }));
}
```

Configuration, schema options, allow entries, fix steps, and suppression syntax live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/dynamodb-access-safety.md).
