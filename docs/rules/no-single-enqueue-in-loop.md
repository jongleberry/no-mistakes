# `no-single-enqueue-in-loop`

Reports a configured single-item enqueue when the prepared per-item proof places
that call inside an open loop or an open `map`, `forEach`, or `flatMap` callback.
Call the configured bulk API once with the collection instead.

## Why and when

One enqueue per element multiplies queue writes by the size of the collection.
A bulk API accepts the collection in one call. The rule is opt-in: with no
configured single targets or single-export pattern it reports nothing, and it does not assume any queue
or database API by name.

## What it catches

A relative target can identify a module from the repository root even when
all source files live in subdirectories.

It reports a direct call, or a bare identifier passed as a callback, whose
resolved import is a configured `options.single` target or matches the configured
single-export pattern without a bulk exemption. The call must already
be in the shared per-item occurrence list, and the construct must be `for`,
`for-of`, `for-in`, `while`, `do`, `map callback`, `forEach callback`, or
`flatMap callback`.

`filter`, `some`, `every`, `reduce`, and `find` callbacks are not reported.
`for await` is reported as `for-of`: that is the shared per-item construct for
both `for-of` and `for await`. A bare callback such as `items.forEach(enqueueItem)`,
a `map` callback nested in `Promise.all`, and a bare `map` callback in a loop
header (`for (const item of items.map(enqueueItem))`) are reported when the
shared proof records that callback. A local wrapper called from the loop, and a
call inside a nested function or arrow, are not followed: those calls have a
different caller and may not run once per item. The rule binds a call only when
the canonical graph resolves that call to an imported module export, so
`deps.enqueueItem` stays out of scope. A configured `options.bulk` target is
never a finding, including when a loop walks batches and calls the bulk API once
per batch. Bulk names the export that already sends the collection. Validation
rejects the same module and export in both lists. A bulk spelling that resolves
to the same callable as a single target, even through a renamed barrel, does not skip that call. A
different bulk export still skips. For explicit lists, the same local name imported from a different module stays
silent. An alias and a namespace member are judged by the resolved module file
and export name. A renamed barrel re-export of an explicitly configured single
target reports even when the query rule is skipped. Static methods such as `Queue.enqueue` match across relative paths by the exported class and method.
A barrel that exports another class under the same name does not match.
For inherited methods the imported class determines the match, even when two classes share an implementation.
Renaming a resolved bulk export to the single export’s name does not make it a single.
Package names and path aliases use the caller's TypeScript resolution scope.
Relative targets, including `.` and `..`, can match the same file from another directory across
tsconfig boundaries. This applies to singles and bulk exemptions. Exact imports of
external packages and factory-created exports still match when the graph
has only the module and export names. A configured path alias
and a relative barrel import can identify the same export. Calls inside the
producer to its own local function stay outside the imported-call scope.

The rule does not count iterations. It reports when the shared per-item proof
includes the call. A `for` whose counter, bound, and step are closed numbers,
and whose body does not rewrite the counter, is not part of that proof, so
`for (let index = 0; index < 1; index += 1)` stays silent. A bound that is not
that proof is still a finding, including when the argument is not the loop
element: `for (let index = 0; index < limit; index += 1) enqueueItem(order)`
reports. A `const` array binding such as `const copied = [order]` is not a
closed collection, so `for (const item of copied)` reports. A closed literal
tuple (`["widget"] as const`) is the existing closed-collection proof, and a
`for-of` or array callback over that proof stays silent.

## Valid example

```ts
// src/widgets.ts
export function enqueueItem(item: string): void {
  void item;
}

export function enqueueItems(items: readonly string[]): void {
  void items;
}

// src/index.ts
import { enqueueItems } from "./widgets";

export async function publish(items: readonly string[]): Promise<void> {
  await enqueueItems(items);
}
```

## Counterexample

```ts
// src/widgets.ts
export function enqueueItem(item: string): void {
  void item;
}

export function enqueueItems(items: readonly string[]): void {
  void items;
}

// src/index.ts
import { enqueueItem } from "./widgets";

export function publish(items: readonly string[]): void {
  for (const item of items) {
    enqueueItem(item);
  }
}
```

## Related rules

[`query-reached-per-item`](query-reached-per-item.md) follows configured effect
sinks through helpers. This rule does not. It only matches the configured
single and bulk imports at the per-item call itself. For queue-level retention
and ephemeral job-state checks, see
[Unbounded job retention](unbounded-job-retention.md) and
[Job state as record](job-state-as-record.md).

CLI: `no-mistakes check --root . --format json`.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-single-enqueue-in-loop.md).
