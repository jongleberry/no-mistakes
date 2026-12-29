import sql from "sql-template-strings";
import { query } from "@example/db";
import { LABEL as label } from "./labels";
const cols = sql`id`.append(", ").append(label);
const other = sql`id`.append(", ").append(label);
export function direct() {
  const q = sql`SELECT `;
  q.append(cols);
  q.append(sql` FROM items FOR UPDATE`);
  return query(q);
}
export function chain(flag: boolean) {
  const q = sql`SELECT `.append(cols).append(sql` FROM items FOR UPDATE`);
  if (flag) q.append(sql` NOWAIT`);
  return query(q);
}
export function control(flag: boolean) {
  const q = sql`SELECT `.append(other).append(sql` FROM items FOR UPDATE`);
  if (flag) q.append(sql` NOWAIT`);
  return query(q);
}
