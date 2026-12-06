CREATE TABLE items (id integer);

BEGIN;
CREATE TEMP TABLE items (id integer) ON COMMIT DROP;
COMMIT;

ALTER TABLE items ADD COLUMN label text;

CREATE TEMP TABLE ephemeral_stmt (id integer) ON COMMIT DROP;
ALTER TABLE ephemeral_stmt ADD COLUMN extra text;
