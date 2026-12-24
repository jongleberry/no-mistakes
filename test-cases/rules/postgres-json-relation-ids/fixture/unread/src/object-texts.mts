import { getClient, query } from "@example/db";
import { filter, tail } from "@example/sql";
import { READ, WRITE } from "./shared-texts.mts";

const SQL = {
  get: "SELECT id FROM jobs WHERE id = $1",
  write: "INSERT INTO jobs (payload) VALUES (jsonb_build_object('account_id', $1))",
} as const;

// The object gives the same answer as its text passed plainly: quiet for a `SELECT`.
export async function reads(state: string, id: string) {
  const client = await getClient();
  const values: string[] = [];
  let text = "SELECT id FROM jobs WHERE true";
  if (state) {
    values.push(state);
    text += ` AND state = $${values.length}`;
  }
  await client.query({ text, values });
  await query({ text, values });
  await client.query({ text: SQL.get, values: [id] });
  await query({ text: SQL.get, values: [id] });
  const request = { text: "SELECT id FROM jobs", values: [] as string[] };
  if (state) {
    request.text += " WHERE state = $1";
    request.values.push(state);
  }
  await client.query(request);
  request.text += tail(id);
  await query(request);
}

export async function writes(note: string, id: string) {
  const client = await getClient();
  let text = "INSERT INTO jobs (payload) VALUES (jsonb_build_object('account_id', $1))";
  if (note) {
    text += " ON CONFLICT DO NOTHING";
  }
  await client.query({ text, values: [id] });
  await query({ text: SQL.write, values: [id] });
  const request = { text: "INSERT INTO jobs (payload) VALUES (jsonb_build_object('account_id', $1))", values: [id] };
  if (note) {
    request.text += " ON CONFLICT DO NOTHING";
  }
  await client.query(request);
  let chosen = { text: "SELECT 1", values: [id] };
  await query(chosen);
  chosen.text = SQL.write;
  await query(note ? chosen : { text: "SELECT 2" });
}

// The order of the code is not the order in which these run.
export async function otherOrder(ids: string[], next: string) {
  const looped = { text: "SELECT 1", values: ids };
  for (const id of ids) {
    await query(looped);
    looped.text = next;
  }
  const later = { text: "SELECT 1", values: ids };
  const run = () => query(later);
  later.text = next;
  await run();
  let replaced = { text: "SELECT 1", values: ids };
  replaced = JSON.parse(next);
  await query(replaced);
  const removed: { text?: string } = { text: "SELECT 1" };
  delete removed.text;
  await query(removed);
  const unpacked = { text: "SELECT 1", values: ids };
  [unpacked.text] = [next];
  await query(unpacked);
  const appended = { text: "SELECT 1", values: ids };
  const add = () => {
    appended.text += next;
  };
  add();
  await query(appended);
}

export async function filtered(id: string) {
  await query({ text: `SELECT id FROM jobs WHERE ${filter(id)}` });
  await early();
}

export async function early() {
  await query(HOISTED);
}

const HOISTED = { text: "INSERT INTO jobs (payload) VALUES (jsonb_build_object('account_id', $1))", values: ["1"] };

export async function importedPieces(id: string, archive: boolean) {
  await query({ text: `${READ} WHERE id = $1`, values: [id] });
  await query({ text: `${WRITE} RETURNING id`, values: [id] });
  await query(archive ? { text: `${READ} LIMIT 1` } : { text: `${WRITE} RETURNING id` });
  const request = { text: `${WRITE} RETURNING id`, values: [id] };
  await query(request);
}
