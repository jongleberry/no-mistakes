# pagination-no-exact-limit-has-next

## Why

When a fetch returns exactly `limit` rows, the last row might be the last row in the dataset. A flag derived from equality can send callers to an empty page.

A page size often has another name or lives on an options object. The rule
matches only the bounds a project configures, so unrelated lengths and fields
stay untouched. The `bounds`, `rowProperties`, and `literalFetchSizes` options
opt in to page sizes other than `limit`.

Trimming extra rows back to the page size (`page.rows = page.rows.slice(0, 25)`
after fetching 26) leaves exactly 25 rows whether or not an extra row existed, so
comparing the trimmed length to 25 is reported for a literal bound too. The rule is
single-file and best effort: a list sliced directly at its declaration is not judged.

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

## Related rules

- [no-consecutive-unbatched-reads](no-consecutive-unbatched-reads.md)

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/pagination-no-exact-limit-has-next.md)
