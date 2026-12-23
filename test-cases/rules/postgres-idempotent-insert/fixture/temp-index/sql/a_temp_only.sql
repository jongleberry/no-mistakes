CREATE TEMP TABLE staging (id int, a int);
CREATE INDEX staging_id ON staging (id);
ALTER INDEX staging_id RENAME TO staging_id_next;
ALTER TABLE pg_temp.staging ADD CONSTRAINT staging_key UNIQUE (a);
ALTER TABLE staging ADD COLUMN note text;
INSERT INTO items (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT items_derived_key DO UPDATE SET a = EXCLUDED.a;
