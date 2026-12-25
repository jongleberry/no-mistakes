---
section: checks
---

### PostgreSQL rules read unread query branches and fragment holders

[EXPLAIN write rollback](../rules/postgres-explain-write-rollback.md)
(`postgres-explain-write-rollback`) and
[JSON relation ids](../rules/postgres-json-relation-ids.md)
(`postgres-json-relation-ids`) read more of the queries they already judge,
so each can newly say that a query could not be read — an advisory by default
(with `unanalyzable: report`, one that can fail the EXPLAIN rule):

- A query chosen by `? :`, `??`, `||` or `&&` where any branch cannot be read,
  such as `query(flag ? "SELECT 1" : buildPlan(id))`. The read branches no
  longer stand for the unread ones. A choice whose branches are all read
  completely stays quiet.
- A statement that follows a known one and cannot be read, such as
  `` `SET LOCAL statement_timeout = 0; ${statement}` ``. A second statement
  that is read completely stays quiet.
- The JSON rule also reads `EXPLAIN ANALYSE`, the second spelling, in front
  of an unread statement.
- A `{ text, values }` object passed to a forwarding helper whose SQL argument
  is not the first, such as `forward(query, request)`, is now judged like the
  same object passed plainly. A use of it that another function writes is no
  longer lost when a sibling scope has a local or a parameter of the same name.

The saved EXPLAIN
[examples](../../test-cases/rules/postgres-explain-write-rollback/fixture/unread/src/use.mts)
show the reported and quiet forms, and the JSON examples have
[advised](../../test-cases/rules/postgres-json-relation-ids/fixture/unread-columns/src/advised.mts)
and
[quiet](../../test-cases/rules/postgres-json-relation-ids/fixture/unread-columns/src/quiet.mts)
queries.

PostgreSQL rules that report unresolved SQL, such as the
[lock inventory](../rules/postgres-lock-inventory.md), can now report a query
whose statement splices a fragment that a variable holds in an object or array
and gives to a helper where the query runs, or one an imported constant holds,
as in ``sql`... ${WHERE_CLAUSE}` ``. The lock of a fragment the rules can
follow is read where the fragment is written, so it can be a new finding
there. What cannot be followed is unresolved instead, also when the query
takes no lock. An imported name in a hole is decided the other way round now:
only an export that is, holds or may be a fragment — a trusted tagged template,
a call on the tag, an object or array holding one, or a value typed as
`SQLStatement` — leaves the query unresolved. Calculations, arrays and objects
of plain values, enum members, booleans, a `let`, a name through a barrel and a
name from a package are bound values, so ordinary queries that use one stay
read. A variable of plain values reaches a helper as the scalar it is, with
every tag; only a variable with something in it that looks like a fragment is
followed, and a part of one whose text is not known still lets a tag that binds
every value, such as `sql-template-strings`, read the query. The saved
[constant](../../test-cases/rules/postgres-lock-inventory/fixture/imported-constant-holes/src/uses.mts)
and
[variable](../../test-cases/rules/postgres-lock-inventory/fixture/imported-fragments-variable-holders/src/plain-uses.mts)
examples show both sides.
