import { query } from "@example/db";
import { log } from "@example/log";
import { addEvent, addNote } from "./helpers.mts";

// A query that was not read may write an ID into JSON.
export async function unread(id: string, userId: string, statement: string) {
  await query(addEvent(id, userId));
  await query(statement);
  const note = addNote(id, "first");
  log({ note });
  await query(note);
}

// This one is read, and it does.
export async function reported(id: string) {
  await query("INSERT INTO events (payload) VALUES (jsonb_build_object('user_id', $1))");
}

// These are read, or they cannot write a column.
export async function clean(id: string, table: string) {
  await query(addNote(id, "first"));
  await query("SELECT id FROM events");
  await query(`SELECT id FROM ${table}`);
}

export async function reviewed(statement: string) {
  // no-mistakes-disable-next-line postgres-json-relation-ids: only counts rows
  await query(statement);
}
