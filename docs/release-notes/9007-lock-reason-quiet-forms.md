---
section: checks
---

### PostgreSQL lock rules read declared library SQL and stop some advisories

[`postgres-lock-reason`](../rules/postgres-lock-reason.md) and
[`postgres-lock-inventory`](../rules/postgres-lock-inventory.md) take a new
`libraryFunctions` option, which declares which argument of a function from
`importSpecifier` is SQL, or that none is. They now read that SQL when the
rest is the transaction. A lock there without a reason is reported, also at
the call that opens the transaction, where it was silent, and a saved
baseline gains a new lock site. Add the reason, or review the site and accept
it with `--write-baseline --allow-growth`. See the
[saved example](../../test-cases/rules/postgres-lock-reason/fixture/followed-helpers/src/library-sql.mts).

The inventory can also report that it is incomplete, where declared SQL
written at the call inside a helper cannot be read in full. At the call that
opens the transaction, declared SQL that cannot be read in full, such as a
partly interpolated template, is not recorded. Inside a helper, SQL given by
name, by a call or as an object is not read, and the inventory says nothing
about it. A declared function is read when it is imported from
`importSpecifier` or a subpath of it, not from a local file that re-exports
it. Without the option nothing given to a library function is read, and a key
or a label is never read, whatever its text.

Both rules also follow a plain object built once into the library, without
`libraryFunctions` too: a `const` holding the transaction by name and, besides
it, only strings, numbers and booleans, given to the transaction function. A
lock reached through it can now be reported, and a saved baseline can gain a
lock site: add the reason, or review the site and accept it with
`--write-baseline --allow-growth`. Any built object that holds the
transaction, without a spread, plain or not (`{ query, label }`, `{ query:
options.query }`), given to the transaction function with a missing or unread
callback, as in `transaction(next, runClaim)`, gives an incomplete inventory
and an advisory.

A helper that calls `transaction(options ?? {}, ...)` or
`transaction(options || {}, ...)` is now followed, so its lock can be reported.
A `function` callback of a library function is now read like an arrow, and so
is the `query` of a parameter spread into the options, so both can report a
lock that was silent. Two or more properties that can supply `query`, such as
`{ ...defaults, ...options }`, give an incomplete inventory and an advisory.

Both rules report less where `assert` from a package, a `Map` or `Set` key and
a thrown error no longer count as uses that can lock. Remove a disable comment
that is now unused, and prune stale baseline allowances with
`--write-baseline`.
