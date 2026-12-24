import { query } from "@example/db";
import { build, other } from "./build";

export function inlineText(id: string) {
  return query("DELETE FROM users WHERE " + id);
}
export function constText(id: string) {
  const sql = "DELETE FROM users WHERE " + id;
  return query(sql);
}
export function constTemplate(id: string) {
  const sql = `DELETE FROM users WHERE ${id}`;
  return query(sql);
}
export function constHole(id: string) {
  const sql = `SELECT id FROM teams WHERE ${other()}`;
  return query(sql);
}
export function moduleConst() {
  return query(SESSIONS);
}
const SESSIONS = "DELETE FROM users WHERE " + other();
export function letText(id: string) {
  let sql = "DELETE FROM users WHERE " + id;
  return query(sql);
}
export function assignedLater(id: string) {
  let sql;
  sql = "DELETE FROM users WHERE " + id;
  return query(sql);
}
export function appended(id: string) {
  let sql = "SELECT id FROM teams";
  if (id) sql += " WHERE users = " + id;
  return query(sql);
}
export function conditional(id: string) {
  const sql = id ? "DELETE FROM users WHERE " + id : other();
  return query(sql);
}
export function alias(id: string) {
  const base = "DELETE FROM users WHERE " + id;
  const sql = base;
  return query(sql);
}
export function builderCall(id: string) {
  const sql = build("DELETE FROM users WHERE ", id);
  return query(sql);
}
export async function awaited(id: string) {
  const sql = await build("DELETE FROM users WHERE ", id);
  return query(sql);
}
export function cast(id: string) {
  const sql = ("DELETE FROM users WHERE " + id) as string;
  return query(sql as string);
}
export function objectText(id: string) {
  const sql = "DELETE FROM users WHERE " + id;
  return query({ text: sql });
}
export function objectVariable(id: string) {
  const sql = "DELETE FROM users WHERE " + id;
  const request = { text: sql };
  return query(request);
}
export function destructured(id: string) {
  const { sql } = build("DELETE FROM users WHERE ", id);
  return query(sql);
}
export function parameterDefault(id: string, sql = "DELETE FROM users WHERE " + id) {
  return query(sql);
}
export function interpolatedPart(id: string) {
  const where = "users = " + id;
  return query(`SELECT id FROM teams WHERE ${where}`);
}
