# `postgres-catalog-counts`

## Why and when

Use a checked-in baseline to review changes in catalog counts. Configure which
shapes to count. Keep the baseline under the ownership policy for schema changes.

## What it catches

The rule counts objects in schema evidence replayed from configured migration SQL; when migration evidence is absent or incomplete, a saved catalog or live connection can supply the missing facts. SQL shape selectors count both standalone SQL files and statically recoverable SQL embedded in configured TypeScript or JavaScript executor calls. Both unrecoverable executor arguments and recovered SQL that fails to parse follow the configured PostgreSQL unanalyzable-SQL policy.

A query that selects distinct IDs from a choice of tables counts once even
when several table names are possible. Two statements on the same line still
count twice. Each executor call counts independently, and imported statements
use the file and line of the SQL declaration for reporting and exclusions.

A single helper call in a `for...of` loop over a short literal array can
append several pieces of one query. The reader applies the pieces in order,
so a lateral join in a later iteration still counts. A runtime list leaves
the complete query unproven.

Editing a file moves the statements below the edit. A finding is only useful
when it leads to the statement that changed, so SQL statements are compared file
by file, and a file whose count did not change is not named.

New findings append a 12-hex-character hash of each statement's normalized text
to its key (`path:line#ordinal@<short-hash>`). With hashed keys, statements within a
file are matched by `(position, hash)` first and then by `hash` counting duplicates separately,
so a statement that only moved is not listed and appended, inserted, shifted,
and duplicate statements are each named and pointed at on their own line.
Baselines may mix keys with and without a hash.

A file falls back to the position-only behavior whenever a baseline entry in
that file lacks a hash or no longer matches a current statement (for example,
after an earlier edit that kept the file's count equal): a rising count reports
`added objects` only in a file that had none before (or when every baseline
entry matches a current statement), and in any other file whose count rose the
message lists the positions that the baseline lacks and notes that the new
statement can be at another line. A falling count lists `removed objects` when
every current statement in the file matches a hashed baseline entry, or the file
has no statement left; otherwise it lists the unmatched positions as `only in
the baseline`. Two consequences apply whenever a file cannot be matched by hash
or moves across files:

- When one statement goes and another comes in the same file, its count stays
  equal, so the new one is not named, also when another file's count rises.
- A statement moved to another file is listed as new there.

When the catalog is outside the rule's scope, a decrease with no new object
and a retired shape both point to the baseline file.

## Valid example

The baseline JSON
maps shape names to arrays of unique object keys. A shape absent from the
baseline has a count of zero. If a key remains for a shape you removed or
renamed, restore the configured shape or have the baseline owners review
removing its entry.

```jsonc
// db/catalog-counts.json
{
  "leaseTables": ["notification_jobs"],
  "cursorTables": ["search_cursors"]
}
```

```sql
CREATE TABLE notification_jobs (
  lease_token uuid,
  lease_expires_at timestamp with time zone
);

CREATE TABLE search_cursors (
  id uuid
);
```

## Counterexample
If a migration adds another lease table, the rule reports the increased count
and the added object keys. Consolidate or remove the new object, or have the
baseline owners review the increase. If the count decreases, replace the
shape’s baseline array with the current matching object keys, including any
new keys that replaced old ones. An equal count passes, including same-count
replacements.

This baseline has no cursor tables, but the migration creates `search_cursors`.

```jsonc
// db/catalog-counts.json
{}
```

```sql
CREATE TABLE search_cursors (
  id uuid
);
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-catalog-counts.md).
