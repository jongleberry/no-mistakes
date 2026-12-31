import { query } from "@data-stores/psql";

export async function explainPlain() {
  return query("EXPLAIN ANALYZE DELETE FROM items WHERE id = 1");
}
