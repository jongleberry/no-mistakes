import sql from "sql-template-strings";
import { log } from "@example/log";

export function addEvent(id: string, userId: string) {
  const statement = sql`INSERT INTO events (id, payload) VALUES (${id}, jsonb_build_object('user_id', ${userId}))`;
  log({ statement });
  return statement;
}
export function addNote(id: string, note: string) {
  const statement = sql`INSERT INTO events (id, payload) VALUES (${id}, jsonb_build_object('note', ${note}))`;
  console.log(statement);
  return statement;
}
