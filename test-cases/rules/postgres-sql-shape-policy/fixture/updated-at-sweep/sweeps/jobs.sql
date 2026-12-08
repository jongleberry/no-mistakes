-- Flagged: range comparison and ORDER BY on trigger-maintained updated_at
SELECT id FROM orders WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;

-- Flagged: tuple cursor using updated_at
SELECT id, updated_at FROM orders WHERE (updated_at, id) > ($1, $2) ORDER BY updated_at, id LIMIT $3;

-- Flagged: range comparison on updated_at with LIMIT (no ORDER BY)
SELECT id FROM orders WHERE updated_at < now() - interval '1 hour' LIMIT $1;

-- Flagged: ORDER BY updated_at with moddatetime(updated_at) trigger
SELECT id FROM events WHERE status = 'open' ORDER BY updated_at LIMIT $1;

-- Flagged: cursor-driven sweep on updated_at
DECLARE cur CURSOR FOR SELECT id FROM orders WHERE updated_at >= $1 ORDER BY updated_at;

-- Clean: immutable key cursor
SELECT id FROM orders WHERE id > $1 ORDER BY id LIMIT $2;

-- Clean: equality predicate only, no ORDER BY updated_at
SELECT id FROM orders WHERE updated_at = $1 LIMIT 1;

-- Clean: table has updated_at column but no BEFORE UPDATE trigger maintaining it
SELECT id FROM audit_logs WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;

-- Clean: trigger only compares NEW.updated_at without writing it
SELECT id FROM readonly_check WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;

-- Abstain advisory: trigger function is missing from the catalog
SELECT id FROM missing_fn_check WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;

-- Abstain advisory: trigger function body cannot be tokenized
SELECT id FROM unparseable_fn_check WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;

-- Abstain advisory: trigger replaces the whole NEW row
SELECT id FROM whole_row_check WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;

-- Flagged: trigger assigns the column with SELECT ... INTO NEW.updated_at
SELECT id FROM into_check WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;

-- Clean: suppressed idempotent repair sweep
-- no-mistakes-disable-next-line postgres-sql-shape-policy: idempotent repair backfill
SELECT id FROM orders WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;

-- Abstain advisory: unresolved relation in catalog
SELECT id FROM unknown_table WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;

-- Abstain advisory: updated_at wrapped in coalesce() on a trigger-maintained table
SELECT id FROM orders WHERE coalesce(updated_at, now()) > $1 LIMIT $2;

-- Abstain advisory: updated_at wrapped in a cast on a trigger-maintained table
SELECT id FROM events WHERE updated_at::date >= $1 LIMIT $2;

-- Abstain advisory: updated_at wrapped in a function inside ORDER BY
SELECT id FROM orders WHERE status = 'open' ORDER BY greatest(updated_at, now()) LIMIT $1;

-- Clean: wrapped updated_at on a table with no maintaining trigger
SELECT id FROM audit_logs WHERE coalesce(updated_at, now()) > $1 LIMIT $2;

-- Abstain advisory: ORDER BY an alias of a wrapped updated_at
SELECT id, updated_at::date AS day FROM events WHERE status = 'open' ORDER BY day LIMIT $1;
