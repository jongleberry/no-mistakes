import { query } from "@example/db";
import { statement, tail, verb, filter } from "@example/sql";
import { addEvent } from "./helpers.mts";

export async function unread(id: string, userId: string) {
  await query(addEvent(id, userId));
  await query(statement(id));
  await query(`${verb()} INTO events (id) VALUES (1)`);
  await query(`INSERT INTO events (id) VALUES ${tail(id)}`);
  await query(`UPDATE events SET ${tail(id)}`);
}

export async function readOrNotAWrite(id: string) {
  await query(`INSERT INTO events (id, account_id) VALUES (1, 2)`);
  await query(`SELECT id FROM events WHERE ${filter(id)}`);
  await query("DELETE FROM events WHERE " + filter(id));
}
