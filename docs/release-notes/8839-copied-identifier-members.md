---
section: checks
---

- [Unbounded SQL identifiers](../rules/postgres-no-unbounded-sql-identifier.md)
  can now report a value of a parameter after it is copied into a local, as in
  `const column = options.sort` followed by `ORDER BY ${column}`. Before, only
  the direct `${options.sort}` was reported. The same holds for a member of an
  element of a parameter: `${table.name}` in `tables.map(...)` was already
  reported, and `const name = table.name` followed by `${name}` now is too. A
  value from `process.env` or from a query row is now also followed through `||`
  and through a `let` that is not written again, as in
  `const schema = process.env.SCHEMA || 'public'` or `let row = result.rows[0]`,
  followed by `FROM ${schema}.users` or `FROM ${row.name}.users`. A `let` that
  `+=`, `||=`, `??=`, `&&=`, `++`, destructuring or a `for` head writes again
  still counts with its first value, and a write in another function counts
  wherever it stands in the file. A check that a later loop undoes is also
  reported, and so is one that another function can undo: it writes the checked
  value, and a call or an `await` stands between the check and the query. A
  declared type closes a copy only when it declares the member itself: a copy
  through `Partial<...>`, `Required<...>`, `Record<...>` or an array type is
  reported. So is a copy of a member whose type is a string `enum` or
  `keyof typeof X`. To fix a finding, check the value against a list right before
  use, or map it through a `switch` that throws. More forms of such a check are
  accepted now, so other findings can disappear and their saved baseline entries
  become stale.
