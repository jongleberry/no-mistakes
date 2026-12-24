import sql from "sql-template-strings";
import { log } from "@example/log";

export function purgePlan(id: string) {
  const statement = sql`EXPLAIN ANALYZE DELETE FROM events WHERE id = ${id}`;
  log({ statement });
  return statement;
}
export function readPlan(id: string) {
  const statement = sql`EXPLAIN ANALYZE SELECT id FROM events WHERE id = ${id}`;
  console.log(statement);
  return statement;
}
