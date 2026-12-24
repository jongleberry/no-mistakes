import { query } from "@example/db";
import { imported } from "./build";

export function letText(all: boolean) {
  let base = "SELECT id FROM sessions LIMIT 5";
  if (all) base = "SELECT id FROM sessions";
  const sql = base;
  return query(sql);
}
export function memberQuery(client: { query(sql: string): unknown }, all: boolean) {
  let base = "SELECT id FROM sessions LIMIT 5";
  if (all) base = "SELECT id FROM sessions";
  const sql = base;
  return client.query(sql);
}
export function assignedLater(id: string) {
  let base;
  base = "SELECT id FROM teams WHERE " + id;
  const later = base;
  return query(later);
}
export function appended(id: string) {
  let base = "SELECT id FROM invoices WHERE ";
  base += id;
  const middle = base;
  const longer = middle;
  return query(longer);
}
export function conditional(id: string) {
  let base = "SELECT id FROM orders WHERE " + id;
  const either = id ? base : "SELECT id FROM orders LIMIT 5";
  return query(either);
}
export function objectVariable(id: string) {
  const text = "SELECT id FROM coupons WHERE " + id;
  const request = { text };
  return query(request);
}
export function parameterAlias(base: string) {
  const supplied = base;
  return query(supplied);
}
export function importAlias() {
  const shared = imported;
  return query(shared);
}
export function memberChoice(client: { query(sql: string): unknown }, all: boolean) {
  let base = "SELECT id FROM users";
  const either = all ? base : "SELECT id FROM orders LIMIT 5";
  return client.query(either);
}
