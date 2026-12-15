BEGIN;
CREATE TEMP TABLE old_items (id text PRIMARY KEY, g text) ON COMMIT DROP;
ALTER TABLE pg_temp.old_items RENAME TO new_items;
COMMIT;
CREATE TEMP TABLE IF NOT EXISTS new_items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
SELECT id FROM new_items WHERE g = 'x';
