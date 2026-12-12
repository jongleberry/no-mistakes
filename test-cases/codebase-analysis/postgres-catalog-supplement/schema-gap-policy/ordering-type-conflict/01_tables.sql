CREATE TABLE t (id bigint, tags text, LIKE missing_source INCLUDING ALL);
ALTER TABLE t ALTER COLUMN tags TYPE text[] USING ARRAY[tags];
