import { query } from "@example/db";

export function incomplete() {
  return query("SELECT * FROM audit TABLESAMPLE SYSTEM (5)");
}

export function aggregate() {
  return query("SELECT * FROM records r WHERE EXISTS (SELECT count(*) FROM visibility v WHERE v.record_id = r.id)");
}

export function nested() {
  return query("SELECT * FROM audit WHERE name ILIKE (SELECT title FROM records LIMIT 1)");
}

export function guarded() {
  return query("SELECT * FROM records r JOIN visibility v ON r.id = v.record_id WHERE r.title LIKE $1");
}
