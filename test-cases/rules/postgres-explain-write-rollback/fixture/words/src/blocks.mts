import { write } from "@example/db";

// A `DO` block runs its body, so an `EXPLAIN` that the body may run is reported.
export async function reported(filter: string) {
  await write(`DO $$ BEGIN EXECUTE 'EXPLAIN ANALYZE DELETE FROM events'; END $$`);
  await write(`DO LANGUAGE plpgsql $$ BEGIN EXECUTE format('EXPLAIN %s', 'DELETE FROM events'); END $$`);
  await write(`DO $$ DECLARE q text := 'DELETE FROM events'; BEGIN EXECUTE 'EXPLAIN ANALYZE ' || q; END $$`);
  await write(`DO $$ BEGIN EXECUTE $q$EXPLAIN (ANALYZE) DELETE FROM events$q$; END $$`);
  await write(`DO 'BEGIN EXECUTE ''EXPLAIN ANALYZE DELETE FROM events''; END'`);
  await write(`DO $$ DECLARE r record; BEGIN FOR r IN EXPLAIN ANALYZE DELETE FROM events LOOP NULL; END LOOP; END $$`);
  await write(`DO $$ BEGIN EXPLAIN ANALYZE DELETE FROM events; END $$ LANGUAGE`);
  await write(`SELECT 1; DO $$ BEGIN PERFORM run('SET LOCAL x = 1; EXPLAIN ANALYZE DELETE FROM events'); END $$`);
  await write(`DO $$ BEGIN EXECUTE 'EXPLAIN' || ' ANALYZE DELETE FROM events'; END $$`);
  await write(`DO $$ BEGIN EXECUTE 'EXPLAIN ANALYZE DELETE FROM events WHERE ${filter}'; END $$`);
  await write(`DO $$ BEGIN EXECUTE 'EXPLAIN ANALYZE DELETE FROM events; END $$`);
  await write(`DO $$ BEGIN EXECUTE 'EXPLAIN ANALYSE DELETE FROM events'; END $$`);
  await write(`DO $$ BEGIN EXECUTE concat_ws(' ', 'EXPLAIN', 'ANALYZE', 'DELETE FROM events'); END $$`);
  await write(`DO $$ DECLARE q text := 'EXPLAIN'; BEGIN q := q || ' ANALYZE DELETE FROM events'; EXECUTE q; END $$`);
}

// The word is a message, a value, a name or a comment, or the body only defines a function.
export async function quiet() {
  await write(`DO $$ BEGIN RAISE NOTICE 'explain the seed'; DELETE FROM events; END $$`);
  await write(`DO $$ BEGIN RAISE NOTICE 'EXPLAIN %', 1; END $$`);
  await write(`DO $$ BEGIN INSERT INTO events (note) VALUES ('explain'), ('explain the seed'); END $$`);
  await write(`DO $$ BEGIN INSERT INTO events (note, kind) VALUES ('explain', 'analyze'), (lower('explain'), 'x'); END $$`);
  await write(`DO $$ DECLARE explain int := 1; BEGIN explain := 2; END $$`);
  await write(`DO $$ BEGIN /* EXPLAIN ANALYZE DELETE FROM events */ DELETE FROM events; END $$`);
  await write(`CREATE FUNCTION plan_all() RETURNS void AS $$ BEGIN EXECUTE 'EXPLAIN ANALYZE DELETE FROM events'; END $$ LANGUAGE`);
  await write(`INSERT INTO events (id) VALUES (1) ON CONFLICT DO 'EXPLAIN ANALYZE DELETE FROM events'`);
  await write(`DO $$ DECLARE plan json; BEGIN EXECUTE 'EXPLAIN (FORMAT JSON) DELETE FROM events' INTO plan; END $$`);
  await write(`DO $$ DECLARE r record; BEGIN FOR r IN EXPLAIN SELECT id FROM events LOOP NULL; END LOOP; END $$`);
}
