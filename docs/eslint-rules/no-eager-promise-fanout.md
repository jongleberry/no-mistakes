# `no-mistakes/no-eager-promise-fanout`

## Why

An eager iterator starts work before the aggregate waits. Even a small batch can overlap access to a resource that requires serial use.

Immediate calls, including `.call`, `.apply` and template tags, can start the same work. A supplied value skips a parameter default. A synchronous generator body runs when the aggregate consumes its iterator, and static fields run at class definition. Anonymous callbacks can start their own aggregate within a serial function.

A conditional, logical expression, assignment or final comma operand can pass an iterator to the aggregate. Extra arguments and object spreads leave the iterator untouched. Defining a method with a computed name evaluates the name and defers the body.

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

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-eager-promise-fanout.md)
