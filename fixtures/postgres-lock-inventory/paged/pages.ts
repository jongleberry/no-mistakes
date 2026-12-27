import sql from "sql-template-strings";
import { write } from "@example/db";
import { LABEL, joins } from "./labels";

const columns = sql`i.id, i.bin_id, i.label_id`;
const fields = sql``.append(columns).append(", ").append(LABEL).append(sql` AS label`);
const links = sql` `.append(joins("item")).append(sql` LEFT JOIN tags t ON t.id = i.id`);
const source = sql` FROM items i`.append(links);

export function page(options, cursor, size) {
  const q = sql`SELECT `.append(fields).append(source).append(sql` WHERE i.bin_id = ${options.bin}`);
  if (options.label) q.append(sql` AND i.label_id = ${options.label}`);
  if (options.live) q.append(sql` AND i.live`);
  if (cursor) {
    if (options.live) q.append(sql` AND (i.bin_id, i.id) < (${options.bin}, ${cursor})`);
    else q.append(sql` AND i.id < ${cursor}`);
  }
  q.append(sql` ORDER BY i.id DESC LIMIT ${size + 1}`);
  return write(q, options);
}

export function queue(options, cursor, size) {
  const q = sql`SELECT `.append(fields).append(sql` FROM (SELECT `).append(columns)
    .append(sql` FROM items i`).append(options.live ? sql` WHERE i.live` : sql` WHERE NOT i.live`);
  if (cursor) q.append(sql` AND i.id < ${cursor}`);
  q.append(sql` ORDER BY i.id DESC LIMIT ${size + 1}) i`).append(links).append(sql` ORDER BY i.id DESC`);
  return write(q, options);
}

export function reserve(options, cursor, size) {
  const q = sql`SELECT `.append(fields).append(source).append(sql` WHERE i.live`);
  if (cursor) q.append(sql` AND i.id < ${cursor}`);
  q.append(sql` ORDER BY i.id DESC LIMIT ${size}`);
  if (options.reserve) q.append(sql` FOR UPDATE OF i`);
  return write(q, options);
}

export function unknown(options) {
  const q = sql`SELECT `.append(fields).append(source);
  if (options.extra) q.append(options.extra);
  return write(q, options);
}

const changing = sql`i.id`;
export function escaped(options) {
  const q = sql`SELECT `.append(changing).append(source);
  if (options.live) q.append(sql` WHERE i.live`);
  return write(q, options);
}
export function change(text) {
  changing.append(text);
}
