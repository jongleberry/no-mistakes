import { sql } from "@example/db";
import { addSuffix } from "./suffix";

// Each of these can add text to an empty fragment before it completes a name.
export function monthly(month: string) {
  const shard = sql``;
  if (month) shard.append(sql`_${month}`);
  return sql`SELECT id FROM events${shard}`;
}

export function computed() {
  const shard = sql``;
  shard["append"](sql`_archive`);
  return sql`SELECT id FROM accounts${shard}`;
}

export function wrapped() {
  const shard = sql``;
  (shard as Fragment)!.append(sql`_archive`);
  return sql`SELECT id FROM orders${shard}`;
}

export function aliased() {
  const shard = sql``;
  const same = shard;
  same.append(sql`_archive`);
  return sql`SELECT id FROM users${shard}`;
}

export function handedOn() {
  const shard = sql``;
  addSuffix(shard);
  return sql`SELECT id FROM audits${shard}`;
}

export const shared = sql``;
export const fromShared = sql`SELECT id FROM sessions${shared}`;

const listed = sql``;
export { listed };
export const fromListed = sql`SELECT id FROM tokens${listed}`;

export function returned() {
  const shard = sql``;
  return { shard, query: sql`SELECT id FROM exports${shard}` };
}

const fallback = sql``;
export default fallback;
export const fromFallback = sql`SELECT id FROM imports${fallback}`;

// Clean twins: the fragment keeps the text its declaration wrote.
export function unchanged() {
  const shard = sql``;
  return sql`SELECT id FROM invoices${shard}`;
}

export function copied(flag: boolean) {
  const shard = sql``;
  const query = sql`SELECT id FROM payments${shard}`;
  query.append(shard);
  query.append(flag ? shard : sql` WHERE id = ${1}`);
  return sql`SELECT id FROM refunds${(flag && shard) || sql``}`;
}

export function text() {
  const shard = "";
  addSuffix(shard);
  return sql`SELECT id FROM coupons${shard}`;
}

// Appended to, and still apart from the name before it.
export function filtered(id: string) {
  const where = sql` WHERE id = ${id}`;
  where.append(sql` AND deleted_at IS NULL`);
  return sql`SELECT id FROM items${where}`;
}

export function spaced(id: string) {
  const where = sql``;
  if (id) where.append(sql`WHERE id = ${id}`);
  return sql`SELECT id FROM tags ${where}`;
}
