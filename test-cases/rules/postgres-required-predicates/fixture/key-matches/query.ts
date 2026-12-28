import { query } from "@example/db";

export function load() {
  return query(`SELECT r.id FROM records r JOIN visibility v ON r.id = v.record_id
    UNION ALL SELECT r.id FROM records r WHERE r.id = $1`);
}

export function matched() {
  return query("SELECT * FROM records x WHERE EXISTS (SELECT 1 FROM visibility y WHERE y.record_id = x.id)");
}

export function uncertain() {
  return query("SELECT * FROM records x, visibility y WHERE x.id = record_id");
}
