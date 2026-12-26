# pagination-no-exact-limit-has-next

## Why

When a fetch returns exactly `limit` rows, the last row might be the last row in the dataset. A flag derived from equality can send callers to an empty page.

A page size often has another name or lives on an options object. The rule
matches only the bounds a project configures, so unrelated lengths and fields
stay untouched. The `bounds`, `rowProperties`, and `literalFetchSizes` options
opt in to page sizes other than `limit`.

Trimming extra rows back to the page size (`page.rows = page.rows.slice(0, 25)`
after fetching 26) leaves exactly 25 rows whether or not an extra row existed, so
comparing the trimmed length to 25 is reported for a literal bound too. `slice(-25)`
trims the same way, and `slice(0)` leaves the fetched list as it was. `slice(1)`
(cursor row removed) and `slice(0, -1)` (extra row removed) are not trims, so a length check
after them is not reported. A larger cap (`slice(0, 30)` after fetching 25) cannot add
rows, so the check on 25 is still reported. A smaller cap cannot reach 25 by itself and is
not. Rows appended or inserted after that cap can bring the list back to 25; bounded growth
is counted, and unknown or repeated growth means the cap no longer rules the check out. Only a
slice of the same row property is understood: `page.rows = other.slice(0)` replaces the
fetched rows with a list the rule cannot see, so it is not judged. The rule is single-file
and best effort: a list sliced directly
at its declaration is not judged.

A helper that receives a page from its caller cannot show how many records the caller requested. In files dedicated to those helpers, `checkUnverifiedLengths` can flag equality and inclusive comparisons against configured bounds without a visible fetch. It defaults to off because unrelated arrays can have the same length. One flag name can be a user-facing next page and another a batch job's "run again" flag, where an empty last read is intended, so the check can be limited to some of the names. A strict `>` comparison remains valid. Use `checkUnverifiedBindings: ["hasMore"]` to check a variable declaration or direct assignment even when the fetch is elsewhere. This adds no checks on object properties or member assignments, so a batch result can still request an empty final read. The two options are additive and both lists use names from `names`. With either option, enable `literalFetchSizes` for positive integer comparisons such as `rows.length === 100`. Include `"getEffectiveLimit()"` in `bounds` to match direct calls such as `getEffectiveLimit(options) == rows.length` when the fetch is external. Arguments can vary. Keep batch readers that intentionally allow an empty read outside this override.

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

With `rowProperties: ["rows"]`, `const { rows } = await findRows({ limit })` and
`const { rows: users } = …` are the same fetched list as `result.rows`. A nested pattern, a
default value, a computed key, and rows replaced on the result first are not judged. With
`checkUnverifiedLengths`, such destructured rows are reported whatever size the fetch asks for,
because the size can be inside the SQL text.

## Related rules

- [no-consecutive-unbatched-reads](no-consecutive-unbatched-reads.md)

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/pagination-no-exact-limit-has-next.md)
