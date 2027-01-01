---
name: postgresql-rules
description: "Load before writing or reviewing anything that sends SQL to PostgreSQL: a query through pg/node-postgres, Kysely, Drizzle, Prisma, or psql; a repository or data-access function; a migration; an index; or a query plan. Lists the defects to avoid and the patterns that need a stated reason: queries, locks, transactions, schema, migrations, partitioning."
---

# PostgreSQL rules

MUST NOT is a defect. SHOULD NOT needs a stated, measured reason.

## Queries

- MUST NOT build SQL text or identifiers from input; bind values and pick identifiers from a closed allowlist.
- MUST NOT run an unbounded `SELECT`, `UPDATE`, or `DELETE` in a job or endpoint; add a `LIMIT` or required predicates. For a write that must cover one complete child set, declare the indexed parent key with `postgres-bounded-statements` option `completeSetWrites`.
- SHOULD NOT paginate a growing result with `OFFSET`; its cost grows with page depth and concurrent inserts shift rows between pages. Use keyset `(key, id) < ($1, $2)` ordered the same way.
- MUST NOT trust a client page size; clamp it to a static ceiling.
- MUST NOT derive a next-page flag from whether the page is full when rows are filtered or dropped in application code after the query; a short or empty page then hides later rows. Set it from whether the underlying read has more rows (for example, fetch `LIMIT n + 1` before filtering).
- SHOULD NOT let a paginated read scan unbounded work for one page (for example, an ever-wider time window until a row matches); bound the work per page and return the cursor, since unbounded scans time out before the client reaches results or the end.
- MUST NOT query a protected relation without its required predicates (tenant, soft-delete, partition key).
- SHOULD NOT issue one query per item for an input-sized batch when one query can do the same work.
- SHOULD NOT walk a tree or graph with one query per level. Use one bounded `WITH RECURSIVE` query to avoid a round trip per level. Keep separate queries when a lock, commit, or external call must happen between levels, or when the walk needs a visited set that one recursive query cannot keep.
- SHOULD NOT run a query whose result only feeds the next query. Use a join, CTE, or subquery that preserves the same lock and snapshot guarantees. Needing the previous result alone does not justify separate statements. Keep them separate when a lock, commit, or external call must happen in between, when keyset paging bounds memory, or when `EXPLAIN ANALYZE` at realistic size shows the single statement performs worse.
- SHOULD NOT make statement shape depend on row count (one `UNION ALL` arm or one bind list per item); each distinct text gets its own plan and `pg_stat_statements` entry, and a long list can hit the bind-parameter limit. Pass an array (`= ANY($1)`, `unnest`).
- SHOULD NOT look up the same row more than once in one statement through separate joins or scalar subqueries keyed by the same expression; each extra lookup adds another probe per output row. Join it once and project every field from that row.
- SHOULD join or scalar-subquery a plain view by ID only for whole-row JSON embedding with `to_jsonb(v)`, `row_to_json(v)`, or `to_json(v)`. Qualify the row as `v.*` when a view column or a peer column could share the alias name. For individual fields, filters, or sorts, preserve the view's relevant expressions, joins, grouping, and required predicates when querying the base relations. Keep the view and document the reason if a rewrite cannot preserve its access checks. Materialized views can serve column reads directly.
- MUST NOT use `NOT IN (SELECT …)`; NULLs silently drop rows. Use `NOT EXISTS`.
- SHOULD NOT put volatile functions (`random()`, `clock_timestamp()`) in predicates unless per-row evaluation is intended; they are evaluated per row.
- MUST NOT write non-idempotent `INSERT`s on retried paths; use `ON CONFLICT` on a key the retry repeats, not a freshly generated one.
- MUST NOT assign a non-DEFAULT value to a generated column.
- SHOULD NOT write trigger-maintained columns unless the schema allows an explicit override.
- SHOULD NOT `UPDATE t SET c = c` to fire a trigger; the assignment still writes a row version.
- MUST NOT read `COUNT(expr)` as a count of true rows; it counts non-NULL values. Use `COUNT(*) FILTER (WHERE expr)`.
- SHOULD NOT use `COUNT(*) > 0` or `GROUP BY` to test existence or dedupe; use `EXISTS`.
- SHOULD NOT append an optional `OR` predicate to required `AND` filters without parenthesizing the `OR` group; `AND` binds tighter, so the unparenthesized `OR` returns rows the required filters exclude.
- SHOULD NOT cast or wrap an indexed column in a predicate (UUIDs, timestamps); compare the raw column to a bound. Enable `checkTransformedJoins` on `postgres-no-transformed-uuid-predicates` to also check comparisons with wrapped columns on both sides.
- SHOULD NOT filter, join, sort, group, or aggregate on fields inside a `json` or `jsonb` column (for example, with `->`, `->>`, `#>>`, `@>`, `?`, or `jsonb_path_*`), or add an expression index on a JSON path. Store fields used this way as typed columns so PostgreSQL can enforce constraints and collect column statistics. When code already filters on a JSON path, the fix to ask for is the typed columns, filled from the payload, with a plain index on them. A JSON-path index, partial or not, is not an interim step: a review does not offer it as a way to merge now or as relief until the columns land, even with timings or a follow-up promised, and accepts it only when the author has already measured why typed columns cannot work. Returning the document or projecting its fields solely for output is fine.
- SHOULD NOT keep a predicate arm that cannot match when removing it leaves the result unchanged (`OR FALSE`, or `col IS NULL` on a `NOT NULL` column that no outer join or grouping set (`ROLLUP`, `CUBE`, `GROUPING SETS`) null-extends). Leave an intentional empty predicate such as `AND FALSE`; removing it returns rows.
- SHOULD NOT let k in a nearest-neighbor `LIMIT k` grow without a hard maximum (for example, retrying with a larger k until enough filtered rows match, or taking k from the client) unless the caller's contract fixes k; an ever-growing k scans an ever-larger share of the index.
- SHOULD NOT cap or truncate stored product data only to make a query cheap, since the data is silently lost; cap the number of filter terms in the request instead. A cap the product itself defines is fine.
- SHOULD NOT add `MATERIALIZED` CTEs, `LATERAL`, `UNION`, `DISTINCT`, or candidate pools unless `EXPLAIN ANALYZE` at realistic size beats the plain query.
- SHOULD NOT upsert by overwriting every column; it resets an existing row to the inserter's values. Use `DO UPDATE SET` on the columns you own, or `DO NOTHING` then read the row.
- SHOULD NOT upsert with `DO UPDATE SET k = EXCLUDED.k` on the conflict key only to get `RETURNING`; it writes a row version on every call. Use `DO NOTHING`, then read the row.

## Locks, transactions, connections

- SHOULD NOT take row locks unrelated to the work or its serialization invariant.
- MUST NOT lock or upsert several rows in unspecified order; `ORDER BY` the key, or use `SKIP LOCKED` for competing workers.
- MUST NOT hold a transaction or pooled client across an external call or unrelated work, such as a queue enqueue or Redis call; release clients in `finally`. Exception: the enqueue-inside-transaction case in `queue-rules` (the enqueue is the only durable handoff, tolerates collisions, and the worker is idempotent and treats a missing row as a retry).
- MUST NOT request another connection from a pool (`pool.query`, `pool.connect()`, a helper that does) while holding a client or open transaction from that same pool; when every available client is held by work that is itself awaiting another checkout from that pool, those holders wait on each other and can wait indefinitely, ending only if a checkout timeout or the server's idle-in-transaction timeout is set. Use the held client. Exception: work that must commit independently of the open transaction, such as a record that must survive rollback or a read of committed state outside the transaction's snapshot, runs after the transaction ends and the client is released. It may instead run on a separate bounded pool if it takes no lock that waits on the open transaction (for example a foreign-key check against a row that transaction has locked), and if no work holding that pool's client ever requests a connection from the original pool.
- SHOULD NOT use session temp tables as scratch state across several statements on a pooled connection; they pin the connection for the whole job and churn `pg_class` and `pg_attribute` at job rate. Use a keyset statement per batch or `unnest($1::type[])`. A bulk `COPY` into a temp table inside one short transaction is fine when the table is created `ON COMMIT DROP`, so no scratch state stays on the pooled session.
- MUST NOT `Promise.all` statements on one transaction client expecting parallelism; merge them into one statement.
- MUST NOT take session-scoped advisory locks on a connection that returns to a shared pool; they outlive the transaction and stay with the connection.
- MUST NOT read from a replica for read-after-write, locking, or lag-sensitive reads.
- MUST NOT add `BEGIN`/`COMMIT` inside a migration whose runner already wraps it in a transaction.
- MUST NOT run `EXPLAIN ANALYZE` on a write outside a rolled-back transaction.
- SHOULD NOT assert a query plan that depends on statistics from a partial `ANALYZE` sample. PostgreSQL samples heap pages as well as rows, so even a table with few live rows can be sampled partially. Use a compact fixture whose pages and rows fit within the sample limits, or raise the statistics targets until the sample covers the table.
- MUST NOT fold away a statement without keeping the lock or snapshot guarantee it gave.
- MUST NOT write an ORM lock that never executes; lazy querysets take no lock until evaluated, and some ORMs drop the lock on bulk delete.
- MUST NOT lock related tables in different orders on different paths; lock parent before child everywhere.
- SHOULD NOT insert a foreign-key child row in the same transaction before updating a column of the same parent covered by a unique index usable as a foreign-key target. Concurrent transactions can each take `FOR KEY SHARE` during the foreign-key check, then deadlock when each update needs `FOR UPDATE` strength. Update the parent first, or acquire the stronger parent lock before the insert.
- MUST NOT pick which parent to lock from an unlocked read of the child's foreign key; lock that parent, then lock the child and re-check the key, retrying if it moved.
- SHOULD NOT ship a job that locks contended rows without a recovery path for deadlocks, such as bounded retries with backoff.
- MUST NOT keep using a transaction after a statement fails unless it ran in a savepoint you rolled back to; every later statement fails with `25P02`.
- MUST NOT run logging or metrics code that queries the database on the transaction's connection; its failure aborts the transaction.
- MUST NOT rely on `SERIALIZABLE` to stop a racing writer unless each transaction reads rows the other writes. A guard (hold, ban, cancel) must read the rows the writer would change; otherwise SSI orders the writer first with no `40001`.
- SHOULD NOT add `FOR UPDATE` to a subquery or pre-select whose rows the same `UPDATE` or `DELETE` already locks and whose values you do not read; it only adds a second lock order. A `SKIP LOCKED` claim subquery is fine.

## Schema and migrations

- SHOULD NOT add a foreign key without an index on the referencing column; deleting or updating a parent row scans the child table under lock.
- SHOULD NOT store relations as arrays, JSON ids, or type/id pairs; use foreign keys or child rows.
- MUST NOT leave a `NOT VALID` constraint without a later `VALIDATE CONSTRAINT`.
- MUST NOT exceed 63-byte identifiers; PostgreSQL truncates them silently.
- MUST NOT put `now()` or `timestamptz + interval` in generated or index expressions; they are not immutable.
- SHOULD NOT change persistent application schema from runtime or seed SQL. Use migrations for schema changes and scope session settings to the work that needs them.
- SHOULD NOT raise `statement_timeout` or idle timeouts to make slow work fit when you can split, reorder, or shrink the work. An indivisible step, such as building an index on a large table, may use a higher timeout scoped to that step.
- MUST NOT update append-only history rows, or delete them outside a retention policy.
- SHOULD NOT create an append-only history or audit table (changes, revisions, attempts, an audit log) without a stated retention window, since it grows without bound. Choose a retention method that fits the table's size; for a large table, partitioning by a time-ordered key lets expired partitions be dropped whole instead of deleted row by row. A table that must keep every row indefinitely, for example for a legal hold, states that instead.
- SHOULD NOT add a `NOT NULL`, unique, or check constraint to an existing table without checking whether existing rows satisfy it.
- SHOULD NOT let a constraint violation caused by request input (`23514` check violation, `22001` value too long) reach the response as a 500 or with the driver's message; answer with a client error.
- SHOULD NOT write a request value into a length-bounded column (`varchar(n)`, or a length check) without the same bound in the request validator.
- MUST NOT rename or renumber a migration after it has run in any shared environment.
- MUST NOT edit a versioned migration after it has succeeded in any shared environment; add a new migration instead. A versioned migration that failed and has not succeeded in any shared environment may be corrected, including when it succeeded only on a local database. Undo every partial effect, including a success recorded only on a local database and changes to existing rows and schema, and remove the failed history entry before running it again; a later migration cannot retry an invalid statement or clear that entry. If the migration succeeded in one shared environment and failed in another, leave the file unchanged. Undo every partial effect in the failed environment and remove that failed history entry, then run the unchanged file there. If the statement is still invalid after that cleanup, align only the schema and data the migration needs with an environment where the migration succeeded. During recovery, preserve unrelated existing rows and schema objects. Repeatable or run-on-change migrations (Flyway `R__`, Liquibase `runOnChange`) are meant to be edited.
- SHOULD NOT create the same function or index in more than one migration while an earlier definition is still present. A repeated function leaves only the last body, and `CREATE INDEX` on an existing name fails or no-ops. A later migration may `CREATE OR REPLACE` a function to change it, or recreate an index after an earlier migration drops it.
- MUST NOT run code that depends on a migration before that migration is applied; order the deploy so the migration runs first, or expand first.
- SHOULD NOT build an index on a populated table without `CONCURRENTLY`, outside the migration's transaction; a failed build leaves an `INVALID` index to drop before retrying. A partitioned parent cannot build concurrently: build each partition's index concurrently, then create the parent index `ON ONLY` and attach them.

## Partitioning

- SHOULD NOT partition a table without evidence that partitioning helps retention, query performance, or maintenance.
- SHOULD NOT read individual partitions in ordinary application queries. Query the parent with partition-key bounds when available.
- SHOULD NOT omit partition-key bounds from queries that can use partition pruning. Check pruning in the plan.
- MUST NOT, when a partitioned history table is retired by dropping or detaching partitions, let a live row's pointer or foreign key into it block that step (`ON DELETE RESTRICT` or `NO ACTION`, or a reference the retirement step does not clear first); `ON DELETE` actions do not fire on `DROP` or `DETACH PARTITION`. A plain `DROP` of a partition is refused while any foreign key points into the partitioned table, even after the pointers are nulled, and `DETACH` (plain or `CONCURRENTLY`) fails while any row still references the partition. Retire it in this order, keeping writers from adding a new reference from the pointer cleanup until the drop: clear the pointers and `DETACH` the partition; then, only when the history may be deleted rather than archived, drop any foreign key that references that partition directly rather than the parent and `DROP` the detached table.
- SHOULD NOT infer commit order from UUIDv7 values alone.
