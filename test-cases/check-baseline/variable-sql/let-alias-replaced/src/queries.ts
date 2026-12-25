import { query } from "@example/db";

export function letText(all: boolean) {
  let base = "DELETE FROM users LIMIT 5";
  if (all) base = "DELETE FROM users";
  const sql = base;
  return query(sql);
}
export function memberQuery(client: { query(sql: string): unknown }, all: boolean) {
  let base = "DELETE FROM users LIMIT 5";
  if (all) base = "DELETE FROM users";
  const sql = base;
  return client.query(sql);
}
export function assignedLater(id: string) {
  let base;
  base = "DELETE FROM teams WHERE " + id;
  const later = base;
  return query(later);
}
export function appended(id: string) {
  let base = "SELECT id FROM invoices WHERE ";
  base += "paid OR " + id;
  const middle = base;
  const longer = middle;
  return query(longer);
}
export function conditional(id: string) {
  let base = "DELETE FROM orders WHERE " + id;
  const either = id ? base : "SELECT id FROM orders LIMIT 5";
  return query(either);
}
export function objectVariable(id: string) {
  const text = "DELETE FROM coupons WHERE " + id;
  const request = { text };
  return query(request);
}
export function parameterAlias(id: string) {
  let base = "DELETE FROM users WHERE " + id;
  const supplied = base;
  return query(supplied);
}
export function importAlias(id: string) {
  let imported = "DELETE FROM users WHERE " + id;
  const shared = imported;
  return query(shared);
}
export function memberChoice(client: { query(sql: string): unknown }, all: boolean) {
  let base = "DELETE FROM users";
  const either = all ? base : "SELECT id FROM orders LIMIT 5";
  return client.query(either);
}
