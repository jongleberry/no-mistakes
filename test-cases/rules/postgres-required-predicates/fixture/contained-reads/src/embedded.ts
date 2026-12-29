import { query, sql } from "@example/db";

export function untaggedTable() {
  return query("CREATE TABLE embedded_snapshot AS SELECT r.id FROM records r");
}

export function taggedView() {
  return query(sql`CREATE VIEW embedded_view AS SELECT r.id FROM records r`);
}

export function untaggedCopy() {
  return query("COPY (SELECT r.id FROM records r) TO STDOUT");
}

export function taggedCursor() {
  return query(sql`DECLARE embedded_cursor CURSOR FOR SELECT r.id FROM records r`);
}

export function untaggedControl() {
  return query(
    "CREATE TABLE embedded_control AS SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id",
  );
}

export function taggedMaterializedControl() {
  return query(
    sql`CREATE MATERIALIZED VIEW embedded_materialized_control AS SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id`,
  );
}

export function untaggedCopyControl() {
  return query(
    "COPY (SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id) TO STDOUT",
  );
}

export function taggedCursorControl() {
  return query(
    sql`DECLARE embedded_control_cursor CURSOR FOR SELECT r.id FROM records r JOIN visibility v ON v.record_id = r.id`,
  );
}
