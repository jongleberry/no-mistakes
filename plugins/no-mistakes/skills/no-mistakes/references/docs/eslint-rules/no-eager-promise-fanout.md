# `no-mistakes/no-eager-promise-fanout`

## Why

An eager iterator starts work before the aggregate waits. Even a small batch can overlap access to a resource that requires serial use.

Storing the batch first changes nothing: `const tasks = pieces.map(dip)` followed by
`Promise.all(tasks)` or `Promise.all([first, ...tasks])` in the same function is reported.
A `let`, or a batch handed to another function, as in
`const jobs = await loadJobs(pieces.map(dip))`, is not followed.

## Disallowed

```ts
async function glaze(pieces) { await Promise.all(pieces.map(dip)); }
```

## Allowed

```ts
async function glaze(pieces) { for (const piece of pieces) await dip(piece); }
```

## Related rules

- [`postgres-no-unbounded-query-fanout`](postgres-no-unbounded-query-fanout.md)

## Options

Select declarations, variable-bound functions and methods by name in `functions`. Use lint overrides to select files. Global Promise `combinators` default to all, allSettled, any and race. Eager `methods` default to map, flatMap and forEach. Both lists replace their defaults. Immediate argument evaluation includes spreads and inline invocations. Inline calls include template tags, call and apply. Static array spreads determine which defaults run. Anonymous callbacks are checked for their own aggregates. Named nested functions form a separate scope. Set `message` to customize the diagnostic.

```json
{
  "no-mistakes/no-eager-promise-fanout": [
    "error",
    {
      "functions": [
        "glaze"
      ]
    }
  ]
}
```

## Fix

Use a for-of loop and await each operation before starting the next.

## Suppression

Use `no-mistakes-disable-file`, `no-mistakes-disable-line` or `no-mistakes-disable-next-line`.

```ts
// no-mistakes-disable-next-line no-eager-promise-fanout -- isolated demonstration
async function glaze(pieces) { await Promise.all(pieces.map(dip)); }
```
