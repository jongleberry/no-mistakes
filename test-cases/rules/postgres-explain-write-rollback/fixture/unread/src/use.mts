import { query } from "@example/db";
import { statement, tail, verb, filter } from "@example/sql";
import { addEvent, purgePlan } from "./helpers.mts";

export async function unread(id: string, userId: string) {
  await query(purgePlan(id));
  await query(addEvent(id, userId));
  await query(statement(id));
  await query(`/* plan */ ${statement(id)}`);
  await query(`${verb()} FROM events`);
  await query(`EXPLAIN ANALYZE SELECT id FROM events ${tail(id)}`);
  await query(`BEGIN; EXPLAIN ANALYZE DELETE FROM events ${tail(id)}`);
  await query("EXPLAIN ANALYZE " + statement(id));
  await query("/* plan */ " + statement(id));
}

export async function otherStatements(id: string) {
  await query(`SELECT id FROM events`);
  await query(`SELECT id FROM events WHERE ${filter(id)}`);
  await query(`INSERT INTO events (id) VALUES ${tail(id)}`);
  await query("DELETE FROM events WHERE " + filter(id));
  await query(`/* explain */ VACUUM ${tail(id)}`);
}

// A plan without `ANALYZE` runs nothing, whatever the unknown part is.
export async function plainPlans(id: string) {
  await query(`EXPLAIN (FORMAT JSON) SELECT id FROM events WHERE ${id}`);
  await query(`EXPLAIN (FORMAT JSON) SELECT id FROM events WHERE ${filter(id)}`);
  await query({ text: `EXPLAIN (FORMAT JSON) SELECT id FROM events WHERE ${filter(id)}` });
  await query(`EXPLAIN DELETE FROM events ${tail(id)}`);
  await query(`EXPLAIN (ANALYZE false, VERBOSE) DELETE FROM events ${tail(id)}`);
  await query("EXPLAIN (COSTS off) " + statement(id));
}

export async function unknownOptions(id: string) {
  await query(`EXPLAIN ${statement(id)}`);
  await query(`EXPLAIN (${tail(id)}) DELETE FROM events`);
  await query(`EXPLAIN (FORMAT JSON, ANALYZE ${tail(id)}) DELETE FROM events`);
  await query(`EXPLAIN VERBOSE ${statement(id)}`);
  await query(`EXPLAIN (BUFFERS, ANALYZE) SELECT id FROM events ${tail(id)}`);
}
