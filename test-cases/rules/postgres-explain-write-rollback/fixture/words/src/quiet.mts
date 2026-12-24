import { write } from "@example/db";

export async function seed(values: string[]) {
  await write(`ANALYZE events, items`);
  await write(`/* seedExplainData */ ANALYZE events, items`);
  await write(`INSERT INTO events (id) VALUES ${values.join(", ")}`);
  await write(`/* seedExplainData */ INSERT INTO events (id) VALUES ${values.join(", ")}`);
  await write(`ANALYZE explained_events, items`);
  await write(`-- explain the seed\nVACUUM (ANALYZE) events`);
  await write(`INSERT INTO events (note) VALUES ('EXPLAIN') ON`);
  await write(`SELECT explain FROM events WHERE`);
  await write(`ANALYZE "explain"; VACUUM (`);
  await write(`DO $$ BEGIN EXPLAIN ANALYZE DELETE FROM events; END $$ LANGUAGE`);
  await write(`CREATE FUNCTION plan_events() RETURNS void AS 'EXPLAIN ANALYZE DELETE FROM events' LANGUAGE`);
  await write(`SELECT 1 /* EXPLAIN`);
  await write(`SELECT 1 -- EXPLAIN\n, 'unterminated`);
}
