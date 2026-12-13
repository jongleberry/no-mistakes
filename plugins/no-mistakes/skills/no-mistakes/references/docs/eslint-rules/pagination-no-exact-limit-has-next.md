# pagination-no-exact-limit-has-next

## Options

Enable this rule explicitly. The optional `names` array replaces the default flag names `hasNext` and `hasMore`. The rule checks variable initializers, assignments, and object properties comparing a fetched list's length to the identifier `limit` with equality or greater-than-or-equal, including reversed operands. It looks for a local constant initialized by a call and leaves array literals and local slices alone. It recognizes a fetch for one extra row when the list is a local constant initialized by a call that takes `limit + 1` directly, via a `limit` or `take` option, or via a corresponding query builder method. It follows `offset`, `skip`, and `orderBy` modifiers while looking for the nearest limit.

## Fix

Fetch one extra row, derive the flag with `rows.length > limit`, then slice the result to the requested size.

## Suppression

```js
const rows = await findRows({ limit });
// no-mistakes-disable-next-line pagination-no-exact-limit-has-next -- support a legacy flag contract
const hasNext = rows.length === limit;
```
