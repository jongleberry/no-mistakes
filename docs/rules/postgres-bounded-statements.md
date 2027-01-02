# `postgres-bounded-statements`

Embedded SQL is supported in JavaScript and TypeScript. At maximum effort,
configured drivers also support Rust, Python, C# and Swift.

Reading a sibling field with `const { k } = r` preserves the same evidence
about `r.query(...)` as reading `r.k`. The checks can still inspect the SQL
and report an unbounded read. Passing the receiver to another function or
replacing its query method can change which function runs.

A limited page can identify rows across partitions or inheritance children
with `target.tableoid = page.tableoid AND target.ctid = page.ctid`.
A tuple address can repeat in different physical tables, so matching only
`ctid` is insufficient when the target spans multiple tables.

An `UPDATE` that joins every primary-key column to one `pg_temp` table
can change only rows whose keys appear in that table. The diagnostic still
reports an uncapped write because the session can stage any number of keys.
Matching only part of a composite key leaves the general warning in place.

## Why and when

See [rationale](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-bounded-statements-rationale.md).

## What it catches/requires

See [proof cases](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-bounded-statements-proof.md).

When an inner join fixes each input’s primary key to a constant, it can
return at most one row. A catalog warning about an unrelated migration-only
table leaves that proof intact when the database catalog confirms both keys.

With migration-only evidence, the rule still checks unrelated relations when
replay proves the dependencies of a conditional index drop. The scoped warning
identifies each omitted relation and its available migration locations.

A lookup by a unique key can return at most one row per input value.
For example, when `parts.id` is the primary key, both forms below bound
the lookup, even inside a materialized CTE.

```sql
SELECT * FROM parts WHERE EXISTS (
  SELECT 1 FROM unnest($1::uuid[]) AS batch(k) WHERE batch.k = parts.id
);
SELECT * FROM parts WHERE id IN (SELECT batch.k FROM unnest($1::uuid[]) AS batch(k));
```

The `EXISTS` proof requires a subquery that selects a literal such as
`SELECT 1`. Its only source must be `unnest` of one caller-supplied array
with a one-column alias such as `batch(k)`. The entire `WHERE` clause must
directly equate that qualified input column to the qualified outer key,
in either order. Other shapes still report unless another bound applies.
For example, a non-unique category can match many parts per input, and
an `OR` can admit unrelated rows.

A lookup by a list of lower-case names is as safe as one by a list of ids when each
name can match one row. The rule accepts `LOWER(handle) = ANY($1)` when a unique
index holds `lower(handle)`, or when `handle` is a unique `text` or `varchar` column
and a `CHECK` keeps it in lower case. It still reports the query when a partial index needs a condition that
the query does not state, or when another `OR` arm tests a column that is not unique.

With `materializedBodies: report`, the same key proof applies inside
`ARRAY(SELECT ...)`, `IN (SELECT ...)`, `NOT IN (SELECT ...)`,
`= ANY (SELECT ...)` and `= ANY(ARRAY(SELECT ...))`.
For example, `ARRAY(SELECT b.title FROM books b WHERE b.id = a.book_id)`
returns at most one title per outer row when `books.id` is unique. Another
condition joined with `AND` can only remove rows. An `OR` that admits other
books, a partial key or an inner alias that hides `a` leaves the pool unbounded.
Negating membership changes which outer rows pass. It does not change how
many rows the body reads. A `NOT IN` body needs no bound of its own when
a two-part reference such as `a.author_id`, from the query directly around it, fixes
a complete key. A schema-qualified outer column, or one from a query further out,
is not followed yet, so that body still needs its own bound. The outer query still
needs its own bound too.

The [bounded lookups](../../test-cases/rules/postgres-bounded-statements/issue-9081/fixture/lookups.sql)
and [open queries](../../test-cases/rules/postgres-bounded-statements/issue-9081/fixture/open.sql)
show both sides.

When a configured catalog file is missing, matching migrations can still
prove a primary key lookup is bounded. A lookup on a column without a unique key can
still produce a finding. The report names the missing file in a warning.

A subquery's row cap can bound an outer key lookup when its bare column reads
resolve locally. A bare key requires complete relation evidence and a single
visible owner. Gaps confined to routines do not obscure that owner. A partial column alias list preserves the remaining names
from a table or view. Qualify the relation with its schema when the proof
depends on the catalog layout.
When the catalog cannot establish the layout of an aliased source, a possibly
correlated read prevents the cap from bounding the lookup. For scalar queries
with set operations, the rule credits a correlated predicate in the arm that
contains it.

When migrations are configured but prove no table, and no selected file declares
one, the rule reports once that row bounds were not checked. A wrong folder name
would otherwise give a run that looks clean and checked nothing against a table.

## Valid example

For these examples, a SQL-only configuration reads `db/queries.sql`. Both examples use
this complete catalog snapshot, including valid, immediate primary-key indexes:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "accounts": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "name": {"dataType": "text", "nullable": false}},
      "primaryKey": {"columns": ["id"]},
      "indexes": {
        "accounts_pkey": {
          "accessMethod": "btree", "unique": true, "primary": true,
          "valid": true, "ready": true, "live": true, "immediate": true,
          "keys": [{"column": "id", "expression": "id"}]
        }
      }
    },
    "orders": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "account_id": {"dataType": "uuid", "nullable": false}},
      "primaryKey": {"columns": ["id"]},
      "indexes": {
        "orders_pkey": {
          "accessMethod": "btree", "unique": true, "primary": true,
          "valid": true, "ready": true, "live": true, "immediate": true,
          "keys": [{"column": "id", "expression": "id"}]
        }
      }
    },
    "invoices": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "paid_at": {"dataType": "timestamptz", "nullable": true}}
    },
    "exports": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "expires_at": {"dataType": "timestamptz", "nullable": false}, "s3_key": {"dataType": "text", "nullable": true}},
      "primaryKey": {"columns": ["id"]},
      "indexes": {
        "exports_pkey": {
          "accessMethod": "btree", "unique": true, "primary": true,
          "valid": true, "ready": true, "live": true, "immediate": true,
          "keys": [{"column": "id", "expression": "id"}]
        }
      }
    },
    "sessions": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "expires_at": {"dataType": "timestamptz", "nullable": false}}
    },
    "currencies": {
      "relationKind": "table",
      "columns": {"code": {"dataType": "text", "nullable": false}}
    }
  }
}
```

```sql
-- db/queries.sql
SELECT id FROM invoices WHERE paid_at IS NULL ORDER BY id LIMIT $1;
SELECT name FROM accounts WHERE id = $1;
SELECT id FROM orders WHERE id = ANY($1::uuid[]);
SELECT COUNT(*) FROM orders WHERE account_id = $1;
WITH c AS (SELECT id FROM exports WHERE expires_at < now() ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED)
  UPDATE exports SET s3_key = NULL FROM c WHERE exports.id = c.id;
SELECT code FROM currencies;   -- allow entry
```

## Counterexample

The first three statements are unbounded under this catalog. The currencies
query keeps the configured table exception in use:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "accounts": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "name": {"dataType": "text", "nullable": false}},
      "primaryKey": {"columns": ["id"]},
      "indexes": {
        "accounts_pkey": {
          "accessMethod": "btree", "unique": true, "primary": true,
          "valid": true, "ready": true, "live": true, "immediate": true,
          "keys": [{"column": "id", "expression": "id"}]
        }
      }
    },
    "orders": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "account_id": {"dataType": "uuid", "nullable": false}},
      "primaryKey": {"columns": ["id"]},
      "indexes": {
        "orders_pkey": {
          "accessMethod": "btree", "unique": true, "primary": true,
          "valid": true, "ready": true, "live": true, "immediate": true,
          "keys": [{"column": "id", "expression": "id"}]
        }
      }
    },
    "invoices": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "paid_at": {"dataType": "timestamptz", "nullable": true}}
    },
    "exports": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "expires_at": {"dataType": "timestamptz", "nullable": false}, "s3_key": {"dataType": "text", "nullable": true}},
      "primaryKey": {"columns": ["id"]},
      "indexes": {
        "exports_pkey": {
          "accessMethod": "btree", "unique": true, "primary": true,
          "valid": true, "ready": true, "live": true, "immediate": true,
          "keys": [{"column": "id", "expression": "id"}]
        }
      }
    },
    "sessions": {
      "relationKind": "table",
      "columns": {"id": {"dataType": "uuid", "nullable": false}, "expires_at": {"dataType": "timestamptz", "nullable": false}}
    },
    "currencies": {
      "relationKind": "table",
      "columns": {"code": {"dataType": "text", "nullable": false}}
    }
  }
}
```

```sql
-- db/queries.sql
SELECT id FROM invoices WHERE paid_at IS NULL;
UPDATE exports SET s3_key = NULL WHERE expires_at < now();
DELETE FROM sessions WHERE expires_at < now();
SELECT code FROM currencies; -- Keep the configured allow entry in use.
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-bounded-statements.md).

## Interpolated identifiers

A loop over a fixed list of tables can issue a different statement for each
table. The rule checks each member separately. For example, if a query adds
`LIMIT 1` only when `table === 'a_votes'`, the finding for an unbounded
`b_votes` query names `table = 'b_votes'`. Columns from the same row stay
paired with their table. Independent choices multiply, and more than 64
combinations make the statement unanalyzable. A literal lookup counts only
the first matching row for each reachable key, even in longer literal lists.
A named string union has the same identifier budget as an inline union.
An empty string can select a conditional SQL clause but cannot supply an
identifier. Passing a shadowing parameter or local to another function
does not expose the module list.

A finite set stays finite when a module-level `const` takes the result of
`.map`, `.flatMap` or `.filter` directly. The same holds for `.map` or
`.filter` on an array field of a known row. Choosing between two rows
(`cond ? ROWS[0] : ROWS[1]`) or two literal keys in a `.find` comparison
also leaves a finite set. The rule can check each possible table even
when the condition depends on runtime data.

A table list built from other lists counts too. Spreads of `.map`, `.flatMap`
and `.filter` over closed lists are evaluated statically, including pure
nested chains, so generated table sets are checked member by member. The
receiver of one of those methods may also be an inline array literal,
parenthesized or not and with or without `as const` or `satisfies`. A callback
that calls a function, reads state outside the elements it closes over or has a
block body leaves the set open, and the finding names that callback. `&&` and
`||` read their right side only when the left does not decide, as in JavaScript.
A read-only `.slice` or `.concat` on a list leaves that list closed, though a
set built from it stays open. After `.find` and an early exit on a missing
member, the fields of the found row expand over every member, because `find`
can return any of them, including when the destructuring sits in a block nested
after the exit. The key the `find` compared against (`voteTable` in
`c.table === voteTable`) equals the found row's field past the exit, so a
conditional on it is decided per member. That holds only for a key declared in
the same block as the find and read in the same function. It does not hold when
the file assigns the key (including a repeated `var` initializer), or when a
second find uses the same key. A callback may destructure its element
(`([table, column]) => ...`, `({ table }) => ...`) with plain names. A `const`
text built as `LIST.map(callback).join('sep')` over a closed module-level array
with a literal separator is one closed string, spliced into the statement. More
than 64 members, or a joined text over 4096 bytes, stays open, and so does a
local array unless it is a
[local list](../postgres-facts/finite-sql-alternatives.md#local-lists). The
callback of a joined text may also call a function of the same file that only
[formats its arguments](../postgres-facts/closed-identifiers.md#column-lists).
When an arrow callback cannot run because its receiver is open, the finding
names that callback; a callback that is not an arrow function (`map(toTable)`)
gets the non-arrow reason without a name.

A type annotation is a static fact, so an imported element type expands to its
declared members. Imported string-union aliases share the 64-member identifier
budget. A filtered list's element type still names every member of the
source list, but the statement is checked for the members the filter keeps: a
caller can pass an excluded member and still compile, which the check does not
model. When SQL depends on the runtime contents of an imported list or
catalog, the check needs proof that no importer writes to it. Examples include
`.filter`, `.map().join()` over an imported tuple, `for...of` over an imported
list, a guarded `.find`, guarded `NAME[position]` with a `number` position,
and `catalog[key]`.
Numeric literal index reads (`LIST[0]`) on
string lists and safe local `.find` reads do not count as writes; indexed
writes, dynamic keys, and escaping `.find` results still do.

When SQL analysis reads an exported list as a runtime value inside a function,
the list is another module's to write, so it stays
open unless it is a literal `as const` list and every importer in the checked
tree only reads it. This importer scan does not run for a type-only
`(typeof LIST)[number]` expansion. `as const` alone is a type: a cast, or a
row handed to a function that takes a mutable type, writes it anyway, so the
importers are read too. Any use the check cannot follow keeps the list open.
This trades some recall for not proving a statement safe against names that
can change. It cannot see code outside the checked tree, or an import it
cannot resolve.

At module scope a call such as `configure()` or an `await` between export
and projection gives other code time to change the list. The check then
leaves the projection open. Spreading a list copies the container, so
exporting either list exposes the same row objects. A copy of strings
already made before the call keeps its own values. Project primitive fields
before the call, or keep the list and all copies sharing its rows private.

Guards narrow the members a call can receive. Inside `if (table === 'a_votes')`,
after `if (table === 'a_votes') return` or `continue`, and inside a switch
case label, only the rows the comparison admits reach the call, so no finding
is reported for a member the guard excludes. Compound or opaque conditions
prove nothing and keep every member. When contradictory guards exclude every
row, the complete domain is kept instead: dead code is otherwise analyzed
as-if-executed, so findings may still name any member.

A validation guard can close an otherwise open string key for the statements
it dominates: after `if (key !== 'a_votes' && key !== 'b_votes') throw`, or a
`switch (key)` whose default throws, only the listed literals reach the rest of
the block. When the key selects a row through a guarded `.find`, the key
follows that row inside the guard's reach. A literal-union key keeps only the
declared values the row set can return, so a rejected union member yields no
SQL variant and accepted members stay paired with their rows. Outside the
guard's reach, the declared union remains in force.

A mutable array or a lookup such as `TABLES[name]` leaves the possible SQL
open. A record can return inherited properties, so enumerating its own keys
would miss runtime values.
