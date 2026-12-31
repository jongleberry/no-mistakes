# `dynamodb-access-safety`

Static AST analysis for Rust (`aws-sdk-dynamodb`) and TypeScript/JavaScript
(`@aws-sdk/client-dynamodb`, `@aws-sdk/lib-dynamodb`) DynamoDB calls.

Add `go` to `options.languages` for direct AWS SDK v2 reads, writes, batch and transaction
calls using inline input literals on local New or NewFromConfig clients.
For an `unanalyzable` read, write, batch or transaction, expose the SDK constructor
and inline request in the same function. This includes `PutItem`, `UpdateItem`,
`DeleteItem`, `BatchGetItem`, `BatchWriteItem`, `TransactGetItems` and
`TransactWriteItems`. A concrete unrelated receiver can disambiguate a
same-named method. Go parse failures are reported only for files mentioning the SDK path.

Add `python` to `options.languages` for `boto3` low-level clients, sessions,
paginators, and `Table` resources. Structured `Key("...")` expressions support
hyphenated and reserved attribute names via collision-free aliases. Unfiltered
paginators with a static positive integer `PaginationConfig={"MaxItems": N}`
are treated as capped (`PageSize`, `Limit`, zero/dynamic `MaxItems`,
`Select="COUNT"`/dynamic `Select`, and `FilterExpression`/`ScanFilter`/`QueryFilter`
paginators stay flagged). Dynamic `**kwargs` calls, dynamic
`get_paginator` operation names, untraced receivers using DynamoDB keyword
arguments, and receivers conditionally rebound across branches are reported as
unanalyzable. Python parse failures are reported only for files mentioning
`boto3`.

For `unproven-batch-handling`, return the response (including after an error
guard). For nonempty leftovers, raise, panic, return an error, return the
leftovers or retry only those entries. A break, continue, bare return or
return of nil or None alone drops them. For Go, expose a local SDK constructor
and inline input when the receiver comes through an interface, imported type
or embedding struct. Include the configured tenant key in keys and items
and the configured TTL attribute in writes.

For
`unproven-retry-bound`, expose a literal or same-file integer constant as the
attempt limit. Use a counted loop (Go
`for i := 0; i < 4; i++`, Python `for i in range(4)`). Pass a local
`RequestItems` variable, assign it directly from the response's
`UnprocessedKeys` for gets or `UnprocessedItems` for writes, break or return if
empty, then use exponential backoff with jitter (for example, Python's
`time.sleep(2 ** attempt + random.random())`). Keep the
delay unconditional on the retry path. Handle any remaining entries after
exhaustion. Indirect updates and conditional delays remain unproven.

In TypeScript, await an imported timer from `node:timers/promises` or a
promise that calls the global `setTimeout` with its resolver. The check
recognizes the wait on the retry path without proving the duration positive.
Capped, computed and configured durations all work. Supply a positive
duration in production, since zero and omitted durations also match the
timer check. In Go and Python, use a positive literal or a same-file
constant for the base delay when the duration cannot be proven.

After a bounded retry in any of the three languages, return the remaining
subset or response, or surface a failure if entries remain. A success return
or function end can lose items even after a valid wait.

- In Go, return a non-nil error such as `return result, ErrRetriesExhausted`.
  The check uses the declared error slot. An explicit value other than
  literal `nil` signals failure. A bare return forwards the subset only
  when it is the named result. A panic, `log.Fatal`, `log.Fatalf`,
  `log.Fatalln` or `os.Exit` also ends the retry with failure.
- In Python, raise an exception or call `sys.exit`. In TypeScript, throw or
  return `Promise.reject(...)`.
- If a handler in the same function catches the exception, return the
  leftovers or propagate the failure from the handler. Returning success
  there still loses the items.
- When the retry loop sits inside an outer chunking loop, reaching the next
  iteration (falling through or executing `continue`) with leftovers still
  drops them when the outer loop unconditionally replaces `pending`. Combine
  the request lists per table into the next chunk, or append or extend the
  leftover values themselves into a list declared outside the outer loop
  (logging, formatting, or counting `len(pending)`
  leaves handling unproven), return them, fail, or `break` to a continuation
  after the outer loop that returns them or fails. Carrying leftovers into
  the next chunk stays clean when the final leftovers are handled after the
  outer loop.
- To carry leftovers into the next chunk, combine the request lists per table
  (`for table, requests in chunk.items():
  pending.setdefault(table, []).extend(requests)`). Do not merge the maps:
  requests are keyed by table name, so `{**pending, **chunk}` replaces the old
  requests of a table that both hold. A batch holds at most 25 writes
  (`BatchWriteItem`) or 100 keys (`BatchGetItem`), so split a larger one.
- A plain `=` to a variable declared outside the chunk loop
  (`lastFailed = pending`) is reported only when all four hold: the value is
  only the leftovers (pending, a field of it, or a plain copy); the variable is
  mentioned nowhere else in the outer loop, header or body; the path goes on to
  the next chunk (no `break`, `return` or raise); and no condition tests the
  variable after the loop. To fix, `append` or `extend` the leftovers to an
  outer list, or combine the request lists per table. Every other assignment
  counts as saving them, including field and pointer targets. Known limit: an `else`
  branch that only logs does not make `if first is None: first = pending` an
  overwrite.
- A temporary built from the leftovers counts as carrying them, including a
  map merge (`merged = {**pending, **chunk}; pending = merged`), only because
  the rule cannot compare table names. Known limit: a merge which overwrites
  the same table is not reported. A temporary built by another function is
  unproven, so combine inline to have it proven.

To resolve a shared Rust client, declare it in the file that uses it, with
`Client` bound to `aws_sdk_dynamodb` by an import or a full path:

| Declaration | Calls that resolve |
| --- | --- |
| `static C: LazyLock<Client>` or `static C: &'static Client` | `C.op()`, `&*C`, `C.clone()` |
| `static C: OnceLock<Client>`, `tokio::sync::OnceCell<Client>` or `once_cell::sync::OnceCell<Client>` | `C.get().unwrap()`, `C.get().expect(..)`, `C.get_or_init(..)`, `if let Some(c) = C.get()` |
| `fn client() -> &'static Client` (or `&Client`, `Client`) | `client()`, `client().await` |

Inline modules and `use` paths within the file are followed. For any other
report, use one of these forms or pass the client as a `&Client` parameter.
`crate::` paths, other files, associated functions and methods, type aliases,
`once_cell::sync::Lazy`, `LazyLock<Arc<Client>>`, `?`, `match`, `let ... else`
and macro-generated statics are not followed.

## Setup

Enable the opt-in rule with `scope: repository` or `projects:`:

```yaml
rules:
  - rule: dynamodb-access-safety
    scope: repository
```

When a DynamoDB schema JSON or YAML file is committed, configure `schemaPath`
(or inline `schema`) so the rule validates secondary index names, rejects strong
reads on Global Secondary Indexes, and verifies `KeyConditionExpression` keys.

## Options and defaults

| Option | Default | Meaning |
| --- | --- | --- |
| `schemaPath` | unset | Path to a JSON/YAML DynamoDB schema declaration (`tables.<name>.partitionKey`, `sortKey`, `gsis`, `lsis`, `ttlAttribute`, `tenantKeyAttribute`). |
| `schema` | unset | Inline schema object matching the `schemaPath` format. |
| `languages` | `["rust", "typescript"]` | Subset of languages to scan (`"rust"`, `"typescript"`, `"go"`, `"python"`, `"csharp"`, `"swift"`). |
| `include` | `[]` | Restrict analysis to matching repository-relative globs. |
| `exclude` | `[]` | Skip matching repository-relative globs. |
| `allowScans` | `[]` | Scoped `{ file, glob, table, reason }` exceptions for deliberate admin/backfill scans. Unused entries fail under `reportUnusedAllowEntries`. |
| `tenantKey` | unset | Enforce required `attribute` (and optional `requiredPrefix` on static literals) across selected `tables` / `excludeTables`. |
| `ttl` | unset | Enforce configured `attribute` presence on `PutItem` writes for selected `tables` / `excludeTables`. |
| `warnings` | `"advise"` | Policy for efficiency advisories (`"advise"`, `"report"` to fail check, or `"ignore"`). |
| `maxBatchGetItems` | `100` | Static upper bound for `BatchGetItem`. |
| `maxBatchWriteItems` | `25` | Static upper bound for `BatchWriteItem`. |
| `maxTransactItems` | `100` | Static upper bound for `TransactWriteItems` / `TransactGetItems`. |
| `hotKeyLiterals` | `[]` | Additional constant partition-key literals flagged on reads and writes. |
| `customWrappers` | `[]` | Wrapper function/method callees (for example `dynamoHelper.exec`) that forward AWS SDK commands. |
| `unanalyzable` | inherited | Policy (`report`, `advise`, `ignore`) for parse failures, untraceable sends and dynamic inputs needed by configured policies. |

Full configuration with schema, tenant isolation, TTL, and scoped scan allowances:

```yaml
rules:
  - rule: dynamodb-access-safety
    scope: repository
    options:
      schemaPath: ./db/dynamo-schema.json
      warnings: advise
      allowScans:
        - glob: src/admin/**
          table: orders
          reason: Backoffice export job
      tenantKey:
        attribute: tenantId
        requiredPrefix: "TENANT#"
        tables: [orders]
      ttl:
        attribute: expiresAt
        tables: [sessions]
      customWrappers: [dynamoHelper.exec]
```

## Fix

- Replace `Scan` calls with `Query` against the table primary key or a secondary index, or document an administrative backfill under `allowScans`.
- When a local query helper receives the key from its own previous page directly or in an options object — including across a pagination loop (`do ... while (key)`, `while (true)` with a cursor-guarded `break`, reusing the response variable with `r = await page(r.LastEvaluatedKey)`, keeping the key in a non-escaping local object property such as `st.key`, returning the remaining key from a capped loop including `return { all, next: r.LastEvaluatedKey }`, or an async generator) — the check cannot verify that the argument reaches `ExclusiveStartKey` and reports uncertainty instead of a dropped key. Boolean tests of the whole response (`while (r && r.LastEvaluatedKey)`, `if (!r) break`, `r ? ... : ...`) do not count as escapes, while passing the whole response to another function (`handle(r)`) counts as an escape and stays reported. A paging loop that passes the key on and returns early with the matched item (`for (const i of r.Items) if (i.id === id) return i;`, `const hit = r.Items?.find(...); if (hit) return hit;`) is accepted (reporting uncertainty for local helpers); stopping early to return a partial list, count, or flag without the remaining key stays reported as `dropped-continuation-token`. Return the key alongside the items on every other exit, including early returns and capped-loop exits. Breaking after the first page, assigning the key without passing it on every iteration, or logging the key alone still drops it.
- In TypeScript, return the key or a value built from it: encoded (`encode(key)`, `JSON.stringify(key)`, a template literal, `+`, `await`), a method on such a result, a field of the key (`key?.id`), inside an object, array or spread (`...(key && { next })`), or as an argument of a call or `new` whose result is returned (`return reply.send({ items, cursor: key })`). The check does not read what the called function does with the key. `key ?? null` and `key || ""` count. A condition counts only when it tests the same key (`key`, `!key`, `key != null`, ...). Only a `const` that holds one response's key this way counts when it is returned, until one of its members is assigned or deleted directly. A change through a helper, an alias, `Reflect.deleteProperty` or `pop()` is not seen, so it still counts. `let next; if (key) { next = key; }` followed by the return of `next` also counts, when the three statements stand next to each other, the `let` has no value, and the returned object holds nothing but `next`, `res.Items` and literals. Other `let` or `var` values (`let next = encode(key)`), `page.next = encode(key)` and `typeof key === "undefined" ? ... : ...` are still reported: use a `const` and test the key with `key` or `key == null`. Logging the key, `Boolean(key)`, `!!key`, `typeof key`, a comparison and a function that only closes over the key do not count. `cursorOf(res)` and `{ ...res, Items: mapped }` are still reported: return `res.LastEvaluatedKey` by name.
- Cap paginator loops (`for` with explicit `maxPages` / `.take(n)`, or a counter in a `while` loop), or set an explicit `Limit: 1` for single-item lookups, or inspect and propagate `LastEvaluatedKey`.
- The counter of a TypeScript or Rust page loop or batch retry loop can have any name. Write it once in the loop, as an increment that runs on every pass, and compare it with a number or a variable: `do { pagesRead += 1; } while (cursor && pagesRead < 5)`. Declare that variable before the loop and do not write it in the loop, or it is not a limit. Writes in a callback (`rows.forEach(() => total++)`) and by a pattern (`[total] = next`, `let (total, _) = ..`) count for both names. In Rust, so do writes in an inner `loop { .. }`, every assigning operator, also one that lowers the limit (`total >>= 1`), and `&mut total`. Count in one place: a second `n += 1` in an inner loop removes the limit. A write does not count in a block whose last statement leaves the counted loop: `return`, its own `break`, or `break 'pages` out of an inner loop. A write before a `break` that ends only an inner loop does count.
- For `immediate-retry`, the loop has a limit but no wait. Wait between the tries, and make part of the wait random (jitter), so that clients that were throttled together do not retry together: `await pause(Math.random() * 100 * 2 ** n)` with `setTimeout` of `node:timers/promises` imported as `pause`, or `tokio::time::sleep(..).await` with a random `Duration`. The rule checks that there is a wait, not its length.
- Retry only `UnprocessedKeys`/`UnprocessedItems` inside a bounded retry loop with exponential backoff/jitter (`sleep`, `setTimeout`, `backoff`).
- Chunk static batch requests to fit within `BatchGetItem` (`<= 100`), `BatchWriteItem` (`<= 25`), and `Transact*` (`<= 100`) limits, and deduplicate `(TableName, Key)` targets within a single transaction.
- For `post-read-filtering`, narrow the query with a sort-key condition, or put the filtered value in a key or index. A `FilterExpression` that is a variable, parameter or call counts. In Python and TypeScript, only `None`, `undefined`, `null`, or a name bound to nothing else counts as no filter. A TypeScript `input.FilterExpression = undefined` (or `null`) before the call removes the filter, unless another function or the next round of the loop around the call sets it. Inside a nested function, an empty variable or member that its owner sets after that function counts as a filter, but not when the owner only empties it again. A Python generator expression counts as such a function, except directly in a call or a `for` loop. In Rust, Go, C# and Swift, only a field that is not set, or a literal absent value counts: `None` in Rust, `nil` in Go and Swift, `null` or `default` in C#, also written `null!`, `default(string)` or `(string?)null`. There a variable that holds that value still counts. A Go `expr.Filter()` counts. Go inputs held in a variable are not read, so no filter is seen in them.
- For `tenantKey` and `ttl`, a Rust attribute counts only when every path adds it with `.item(..)` or `.key(..)`, and `requiredPrefix` is checked for the literal of each path. Add the attribute before the `match` or `if`, or in every arm. An optional other attribute is no problem.
- A filter added on one path counts for `post-read-filtering` too. TypeScript: a spread of object literals through `&&` or `? :`, or `input.FilterExpression = filter` inside a branch. Rust: `let q = match filter { Some(f) => q.filter_expression(f), None => q }` and the `if ... else` form, also when assigned to `q`. An arm that leaves the function or panics does not count as a path. To fix, narrow the key condition on the path that adds the filter. Known limits, which stay quiet: a spread of an object with unknown keys (`...(on && extra)`), a conditional object held in a variable first (`const extra = filter ? { FilterExpression: filter } : {}`), an input variable that each branch assigns as a whole, a key condition that differs between the paths, and a Rust `match` or `if` with `.send()` called directly on it. Do not use one of these to hide a filter: narrow the read.

## Effort

All static checks and efficiency advisories run at default effort without live AWS credentials or network calls. Set top-level `unanalyzable: advise` for advisory diagnostics, `report` for findings or `ignore` to suppress them independently of `warnings`. Use direct SDK imports, a traceable client or document client, a same-file unconditional factory, a non-escaping `const` `Map`/object registry (guarded, `!`, or `?.` after lookup), or a trusted receiver in `customWrappers`. Joined, coalesced, or replaced values keep wrapper provenance only when every possible value shares the same wrapper (`??=` and `||=` keep the existing value as a possibility). Async, conditional, recursive, reassigned, escaped, or unguarded lookups stay unresolved; unknown `Map`s and pass-through factories (`c => c`) stay unresolved when the code gives evidence they hold clients (client types/casts/`typeof`, entry sources, or another client use), while ordinary `new Map(rows)` and non-client pass-through calls stay quiet. Use static table, item/key, index and key condition inputs where policies need them. The collector does not follow arbitrary factories across files. Local SDK command names and Rust operation chains are clues, never proof of a client. A send with neither a recognizable DynamoDB shape nor a client binding is outside scope.

## Valid example

```ts
import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function getLatestOrder() {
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

## Suppression

Suppress a specific line or file with standard `no-mistakes` directives:

- `// no-mistakes-disable-next-line dynamodb-access-safety -- documented single-page check`
- `// no-mistakes-disable-file dynamodb-access-safety -- legacy migration tool`

## Related

- [`dynamodb analyze`](../docs/cli/dynamodb-analyze.md) inspects extracted static operations directly.
- [`no-mistakes check`](../docs/cli/check.md) runs all configured rules including `--only group:dynamodb`.

### C# and Swift reads

Add `csharp` or `swift` to `options.languages` and scope `include` to the SDK
sources. Import `Amazon.DynamoDBv2` and `Amazon.DynamoDBv2.Model` or
`AWSDynamoDB`. Keep the client constructor and request initializer in the
same block as the read. Use a partition-key Query with a limit in place of a
Scan. Indirect receivers appear in `unresolvedSendLines`.
