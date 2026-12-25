import { query } from "@example/db";
import { filterFor, rowsFor } from "@example/sql";

// Each text is passed plainly, in an object, in a `const` and in a `const` object.
// `wrapped-advised.mts` has the twins of these cases.
function articlesUpdate(id: string) {
  return `UPDATE articles SET title = 'x' WHERE ${filterFor(id)}`;
}

export async function choice(id: string, title: boolean) {
  await query(title ? `UPDATE articles SET title = ${filterFor(id)}` : `UPDATE events SET account_id = ${filterFor(id)}`);
  await query({ text: title ? `UPDATE articles SET title = ${filterFor(id)}` : `UPDATE events SET account_id = ${filterFor(id)}`, values: [] });
  const text = title ? `UPDATE articles SET title = ${filterFor(id)}` : `UPDATE events SET account_id = ${filterFor(id)}`;
  await query(text);
  await query({ text, values: [] });
  const request = { text: title ? `UPDATE articles SET title = ${filterFor(id)}` : `UPDATE events SET account_id = ${filterFor(id)}`, values: [] };
  await query(request);
}

export async function readArm(id: string, title: boolean) {
  await query({ text: title ? `UPDATE articles SET title = ${filterFor(id)}` : articlesUpdate(id), values: [] });
  await query({ text: articlesUpdate(id) || `UPDATE articles SET title = ${filterFor(id)}`, values: [] });
  await query({ text: articlesUpdate(id) ?? `UPDATE articles SET title = ${filterFor(id)}`, values: [] });
}

export async function itemWithAStart(id: string) {
  await query(`WITH moved AS (SELECT id FROM articles WHERE ${filterFor(id)}) SELECT id FROM moved`);
  await query({ text: `WITH moved AS (SELECT id FROM articles WHERE ${filterFor(id)}) SELECT id FROM moved`, values: [] });
  const text = `WITH moved AS (SELECT id FROM articles WHERE ${filterFor(id)}) SELECT id FROM moved`;
  await query(text);
  const request = { text: `WITH moved AS (SELECT id FROM articles WHERE ${filterFor(id)}) SELECT id FROM moved`, values: [] };
  await query(request);
}

export async function otherItems(id: string, title: string) {
  await query(`WITH moved AS (VALUES (${filterFor(id)})) DELETE FROM articles WHERE id = 1`);
  await query(`WITH a AS (SELECT 1), moved AS (UPDATE articles SET title = ${filterFor(id)} RETURNING id) SELECT id FROM moved`);
  await query(`WITH moved AS (SELECT ${title}) SELECT id FROM moved`);
}

export async function secondStatement(id: string) {
  await query(`UPDATE articles SET title = 'x' WHERE ${filterFor(id)}; UPDATE bookings SET guest_id = 1`);
  await query({ text: `UPDATE articles SET title = 'x' WHERE ${filterFor(id)}; UPDATE bookings SET guest_id = 1`, values: [] });
  const text = `UPDATE articles SET title = 'x' WHERE ${filterFor(id)}; UPDATE bookings SET guest_id = 1`;
  await query(text);
  const request = { text: `UPDATE articles SET title = 'x' WHERE ${filterFor(id)}; UPDATE bookings SET guest_id = 1`, values: [] };
  await query(request);
}

export async function conflict(id: string) {
  await query(`INSERT INTO articles (id) VALUES ${rowsFor(id)} ON CONFLICT (id) DO UPDATE SET title = excluded.title`);
  await query({ text: `INSERT INTO articles (id) VALUES ${rowsFor(id)} ON CONFLICT (id) DO UPDATE SET title = excluded.title`, values: [] });
  const text = `INSERT INTO articles (id) VALUES ${rowsFor(id)} ON CONFLICT (id) DO UPDATE SET title = excluded.title`;
  await query(text);
  const request = { text: "INSERT INTO articles (id) VALUES " + rowsFor(id) + " ON CONFLICT (id) DO UPDATE SET title = excluded.title", values: [] };
  await query(request);
  await query(["INSERT INTO articles (id)", rowsFor(id), "ON CONFLICT (id) DO UPDATE SET title = excluded.title"].join(" "));
}

const TEXTS = { all: `SELECT id FROM articles`, old: `SELECT id FROM bookings` } as const;

function choiceOrText(id: string, all: boolean, old: boolean) {
  if (all) return old ? `SELECT id FROM bookings` : `SELECT id FROM articles`;
  return `SELECT id FROM articles WHERE ${filterFor(id)}`;
}

function trimmedOrText(id: string, all: boolean) {
  if (all) return `SELECT id FROM articles`.trim();
  return `SELECT id FROM articles WHERE ${filterFor(id)}`;
}

function memberOrText(id: string, all: boolean) {
  if (all) return TEXTS.all;
  return `SELECT id FROM articles WHERE ${filterFor(id)}`;
}

export async function returned(id: string, all: boolean, old: boolean) {
  await query(choiceOrText(id, all, old));
  await query({ text: choiceOrText(id, all, old), values: [] });
  await query(trimmedOrText(id, all));
  await query(memberOrText(id, all));
}

export async function changedText(id: string, title: boolean) {
  const request = { text: `UPDATE articles SET title = ${filterFor(id)}`, values: [] };
  request.text = title ? `DELETE FROM articles WHERE ${filterFor(id)}` : `UPDATE articles SET title = 'x' WHERE ${filterFor(id)}`;
  await query(request);
  const whole = { text: `INSERT INTO events (id) VALUES (${filterFor(id)})`, values: [] };
  await query(whole);
}

export async function closedInsert(id: string) {
  const text = `INSERT INTO events (id) SELECT id FROM articles WHERE ${filterFor(id)} RETURNING id`;
  await query(text);
  await query({ text, values: [] });
}
