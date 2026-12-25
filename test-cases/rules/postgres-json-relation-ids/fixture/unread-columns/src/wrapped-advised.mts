import { query } from "@example/db";
import { filterFor, movedFor, rowsFor } from "@example/sql";

// Each text is passed plainly, in an object, in a `const` and in a `const` object.
// `wrapped-quiet.mts` has the twins of these cases.
function eventsUpdate(id: string) {
  return pick(id).text;
}

export async function choice(id: string, title: boolean) {
  await query(title ? `UPDATE articles SET title = ${filterFor(id)}` : `UPDATE events SET payload = ${filterFor(id)}`);
  await query({ text: title ? `UPDATE articles SET title = ${filterFor(id)}` : `UPDATE events SET payload = ${filterFor(id)}`, values: [] });
  const text = title ? `UPDATE articles SET title = ${filterFor(id)}` : `UPDATE events SET payload = ${filterFor(id)}`;
  await query(text);
  await query({ text, values: [] });
  const request = { text: title ? `UPDATE articles SET title = ${filterFor(id)}` : `UPDATE events SET payload = ${filterFor(id)}`, values: [] };
  await query(request);
}

export async function unreadArm(id: string, title: boolean, given: string) {
  await query({ text: title ? `UPDATE articles SET title = ${filterFor(id)}` : eventsUpdate(id), values: [] });
  await query({ text: given || `UPDATE articles SET title = ${filterFor(id)}`, values: [] });
  await query({ text: given ?? `UPDATE articles SET title = ${filterFor(id)}`, values: [] });
}

export async function itemOfAHelper(id: string) {
  await query(`WITH moved AS (${movedFor(id)}) SELECT id FROM moved`);
  await query({ text: `WITH moved AS (${movedFor(id)}) SELECT id FROM moved`, values: [] });
  const text = `WITH moved AS (${movedFor(id)}) SELECT id FROM moved`;
  await query(text);
  const request = { text: `WITH moved AS (${movedFor(id)}) SELECT id FROM moved`, values: [] };
  await query(request);
}

export async function otherItems(id: string, body: string) {
  await query(`WITH moved AS (${movedFor(id)}) DELETE FROM articles WHERE id = 1`);
  await query(`WITH a AS (SELECT 1), moved AS (${movedFor(id)}) SELECT id FROM moved`);
  await query(`WITH moved AS (${body}) SELECT id FROM moved`);
}

export async function secondStatement(id: string) {
  await query(`UPDATE articles SET title = 'x' WHERE ${filterFor(id)}; UPDATE events SET payload = '{}'`);
  await query({ text: `UPDATE articles SET title = 'x' WHERE ${filterFor(id)}; UPDATE events SET payload = '{}'`, values: [] });
  const text = `UPDATE articles SET title = 'x' WHERE ${filterFor(id)}; UPDATE events SET payload = '{}'`;
  await query(text);
  const request = { text: `UPDATE articles SET title = 'x' WHERE ${filterFor(id)}; UPDATE events SET payload = '{}'`, values: [] };
  await query(request);
}

export async function conflict(id: string) {
  await query(`INSERT INTO articles (id) VALUES ${rowsFor(id)} ON CONFLICT (id) DO UPDATE SET meta = excluded.meta`);
  await query({ text: `INSERT INTO articles (id) VALUES ${rowsFor(id)} ON CONFLICT (id) DO UPDATE SET meta = excluded.meta`, values: [] });
  const text = `INSERT INTO articles (id) VALUES ${rowsFor(id)} ON CONFLICT (id) DO UPDATE SET meta = excluded.meta`;
  await query(text);
  const request = { text: "INSERT INTO articles (id) VALUES " + rowsFor(id) + " ON CONFLICT (id) DO UPDATE SET meta = excluded.meta", values: [] };
  await query(request);
  await query(["INSERT INTO articles (id)", rowsFor(id), "ON CONFLICT (id) DO UPDATE SET meta = excluded.meta"].join(" "));
}

function readOrWritten(id: string, all: boolean, old: boolean) {
  if (all) return old ? `UPDATE events SET payload = '{}'` : `SELECT id FROM articles`;
  return `SELECT id FROM articles WHERE ${filterFor(id)}`;
}

export async function returned(id: string, all: boolean, old: boolean) {
  await query(readOrWritten(id, all, old));
  await query({ text: readOrWritten(id, all, old), values: [] });
}

export async function changedText(id: string, title: boolean) {
  const request = { text: `UPDATE articles SET title = ${filterFor(id)}`, values: [] };
  request.text = title ? `DELETE FROM articles WHERE ${filterFor(id)}` : `UPDATE events SET payload = ${filterFor(id)}`;
  await query(request);
  const added = { text: `INSERT INTO events (id) VALUES (${filterFor(id)})`, values: [] };
  added.text += filterFor(id);
  await query(added);
}
