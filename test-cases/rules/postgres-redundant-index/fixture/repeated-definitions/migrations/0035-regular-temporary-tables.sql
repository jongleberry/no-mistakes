BEGIN;
CREATE TEMP TABLE scratch_short (id integer);
CREATE TEMPORARY TABLE "Scratch Long" (id integer) ON COMMIT DELETE ROWS;
COMMIT;
CREATE INDEX regular_temp_short_idx ON SCRATCH_SHORT (id);
CREATE INDEX regular_temp_long_idx ON "Scratch Long" (id);
CREATE INDEX qualified_temp_idx ON pg_temp.scratch_short (id);
