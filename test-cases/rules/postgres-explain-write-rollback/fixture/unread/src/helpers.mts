import sql from "sql-template-strings";
import { log } from "@example/log";

export function purgePlan(id: string) {
  const statement = sql`EXPLAIN ANALYZE DELETE FROM events WHERE id = ${id}`;
  log({ statement });
  return statement;
}

export function addEvent(id: string, userId: string) {
  const statement = sql`INSERT INTO events (id, payload) VALUES (${id}, jsonb_build_object('user_id', ${userId}))`;
  log({ statement });
  return statement;
}
