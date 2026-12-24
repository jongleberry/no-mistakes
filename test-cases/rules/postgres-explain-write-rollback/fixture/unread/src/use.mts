import { query } from "@example/db";
import { log } from "@example/log";
import { purgePlan, readPlan } from "./helpers.mts";

// A query that was not read may be a plan that writes.
export async function unread(id: string, statement: string, lead: string) {
  await query(purgePlan(id));
  await query(statement);
  await query(`${lead} DELETE FROM events`);
  await query(lead + " DELETE FROM events");
  const plan = readPlan(id);
  log({ plan });
  await query(plan);
}

// The start of these is known, so the query is a plan.
export async function unreadPlan(statement: string) {
  await query(`EXPLAIN ANALYZE ${statement}`);
}

// These are read, or their start shows that they are not a plan.
export async function clean(id: string, table: string, columns: string) {
  await query(readPlan(id));
  await query("SELECT id FROM events");
  await query(`SELECT id FROM ${table}`);
  await query("SELECT " + columns + " FROM events");
  await query(`-- counts
    SELECT count(*) FROM ${table}`);
}

export async function reviewed(statement: string) {
  // no-mistakes-disable-next-line postgres-explain-write-rollback: only counts rows
  await query(statement);
}
