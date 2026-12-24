import { query } from "@example/db";
import { build, other } from "./build";

export function inlineText(id: string) {
  return query(
    'SELECT id FROM sessions WHERE ' + id,
  );
}
export function constText(id: string) {
  // The sessions of one user.
  const sql =
    'SELECT id FROM sessions WHERE ' +
    id;
  return query(
    sql,
  );
}
export function constTemplate(id: string) {
  const sql = `SELECT id FROM sessions WHERE ${id}`;
  return query(
    sql,
  );
}
export function constHole(id: string) {
  const sql = `SELECT id FROM teams WHERE ${id}`;
  return query(
    sql,
  );
}
export function moduleConst() {
  return query(
    SESSIONS,
  );
}
const SESSIONS = 'SELECT id FROM sessions WHERE ' + other();
export function letText(id: string) {
  let sql = 'SELECT id FROM sessions WHERE ' + id;
  return query(
    sql,
  );
}
export function assignedLater(id: string) {
  let sql;
  sql = 'SELECT id FROM sessions WHERE ' + id;
  return query(
    sql,
  );
}
export function appended(id: string) {
  let sql = "SELECT id FROM teams";
  if (id) sql += " WHERE sessions = " + id;
  return query(
    sql,
  );
}
export function conditional(id: string) {
  const sql = id ? 'SELECT id FROM sessions WHERE ' + id : other();
  return query(
    sql,
  );
}
export function alias(id: string) {
  const base = 'SELECT id FROM sessions WHERE ' + id;
  const sql = base;
  return query(
    sql,
  );
}
export function builderCall(id: string) {
  const sql = build('SELECT id FROM sessions WHERE ', id);
  return query(
    sql,
  );
}
export async function awaited(id: string) {
  const sql = await build('SELECT id FROM sessions WHERE ', id);
  return query(
    sql,
  );
}
export function cast(id: string) {
  const sql = ('SELECT id FROM sessions WHERE ' + id) as string;
  return query(
    sql as string,
  );
}
export function objectText(id: string) {
  // The sessions of one user.
  const sql =
    'SELECT id FROM sessions WHERE ' +
    id;
  return query(
    { text: sql },
  );
}
export function objectVariable(id: string) {
  // The sessions of one user.
  const sql =
    'SELECT id FROM sessions WHERE ' +
    id;
  const request = { text: sql };
  return query(
    request,
  );
}
export function destructured(id: string) {
  const { sql } = build('SELECT id FROM sessions WHERE ', id);
  return query(
    sql,
  );
}
export function parameterDefault(id: string, sql = 'SELECT id FROM sessions WHERE ' + id) {
  return query(
    sql,
  );
}
export function interpolatedPart(id: string) {
  const where = "sessions = " + id;
  return query(
    `SELECT id FROM teams WHERE ${where}`,
  );
}
