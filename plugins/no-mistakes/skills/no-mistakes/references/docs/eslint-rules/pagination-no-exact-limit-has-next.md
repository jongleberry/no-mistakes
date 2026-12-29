# pagination-no-exact-limit-has-next

## Why

When a fetch returns exactly `limit` rows, the last row might be the last row in the dataset. A flag derived from equality can send callers to an empty page.

## Disallowed

```js
async function page(limit) {
  const rows = await findRows({ limit });
  return { rows, hasNext: rows.length >= limit };
}
```

## Allowed

```js
async function page(limit) {
  const rows = await findRows({ limit: limit + 1 });
  return { rows: rows.slice(0, limit), hasNext: rows.length > limit };
}
```

## Options

The `checkUnverifiedBindings` option accepts a list such as `["hasMore"]` to check comparisons even without a visible fetch, limited to variable declarations and direct identifier assignments. Object properties and member writes still follow `checkUnverifiedLengths`. Both options accept names from `names`.

For helpers receiving a list from their caller, use a narrow file override with `{"names":["anotherBatch"],"bounds":["capacity"],"checkUnverifiedLengths":true}`. The `checkUnverifiedLengths` option defaults to false. It covers `==`, `===` and `>=` with length on the left and their reversed forms. Set `literalFetchSizes` too for positive integers. Add `"getEffectiveLimit()"` to `bounds` for direct calls with any arguments. Exclude intentional batch readers, or list only the page flags: `checkUnverifiedLengths` also takes an array of flag names, for example `{"names":["hasNextPage","hasMore"],"checkUnverifiedLengths":["hasNextPage"]}`. A listed name that is not in `names` (or in the default `hasNext` and `hasMore` when `names` is omitted) fails the rule when it loads. The list only limits the unverified check; a visible exact-limit fetch is still reported for every name.

A string array entry checks that name in variable declarations, direct identifier assignments, object properties, and member writes, exactly as before. To limit one name to one writing context, use `{"name":"hasMore","scope":"bindings"}` or `{"name":"hasMore","scope":"properties"}` as the array entry. `bindings` covers variable declarations and direct identifier assignments. `properties` covers object literal properties and member writes. Entries can mix strings and scoped objects, for example `{"names":["hasNextPage","hasMore"],"checkUnverifiedLengths":[{"name":"hasNextPage","scope":"bindings"},{"name":"hasMore","scope":"properties"}]}`. An unknown scoped name fails the rule when it loads, and any other scope value fails option validation. Scoping never disables the verified-fetch check: when the rule can see an exact-limit fetch, both bindings and properties are still reported.


Enable this rule explicitly. The optional `names` array replaces the default flag names `hasNext` and `hasMore`. The rule checks variable initializers, assignments, and object properties comparing a fetched list's length to the identifier `limit` with equality or greater-than-or-equal, including reversed operands. It looks for a local constant initialized by a call and leaves array literals and local slices alone. It recognizes a fetch for one extra row when the list is a local constant initialized by a call that takes `limit + 1` directly, via a `limit` or `take` option, or via a corresponding query builder method. It follows `offset`, `skip`, and `orderBy` modifiers while looking for the nearest limit.

Page bounds beyond `limit` are opt-in:

- `bounds` replaces the default `["limit"]` with exact identifiers or static
  dotted paths, for example `["pageSize", "options.limit"]`. Both operand orders
  match. The `+ 1` overfetch check uses the same bound, so
  `rows.length > pageSize` after fetching `pageSize + 1` stays allowed.
- `rowProperties` lists properties that hold the fetched rows on a result
  object, for example `["rows"]` so `page.rows.length === pageLimit` matches a
  `page` initialized by the fetch call.
- `literalFetchSizes` (boolean) also matches a positive integer such as `25`, but
  for a visible fetch only when the call asks for exactly that many rows (`limit: 25`). A
  `rowProperties` list reassigned to a slice after the fetch (`page.rows =
  page.rows.slice(0, 25)`) is also reported when the fetch asked for 26 rows,
  since the trimmed length is 25 with or without an extra row. A slice cap larger
  than the compared literal (`slice(0, 30)` after fetching 25) is still reported. A
  smaller cap is not by itself, but rows appended or inserted after it can bring the
  list back to the comparison size; bounded growth is counted, and unknown or repeated
  growth means the cap no longer rules the check out. Only a slice of the same row
  property is understood, so `page.rows = other.slice(0)` is silent. A list sliced
  directly at its declaration is not judged.

Example: `["error", { "bounds": ["pageSize"], "rowProperties": ["rows"] }]`.

## Fix

Fetch one extra row, derive the flag with `rows.length > limit`, then slice the result to the requested size.

## Suppression

```js
const rows = await findRows({ limit });
// no-mistakes-disable-next-line pagination-no-exact-limit-has-next -- support a legacy flag contract
const hasNext = rows.length === limit;
```

With `rowProperties: ["rows"]`, `const { rows } = await findRows({ limit })` and
`const { rows: users } = …` are the same fetched list as `result.rows`. A nested pattern, a
default value, a computed key, and rows replaced on the result first are not judged. With
`checkUnverifiedLengths` or `checkUnverifiedBindings` for the corresponding flag, comparisons on these destructured rows are reported whatever size the fetch asks for,
because the size can be inside the SQL text.

## Related rules

- [no-consecutive-unbatched-reads](no-consecutive-unbatched-reads.md)
