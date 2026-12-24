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
