import type { PoolClient } from "@data-stores/psql";

export async function explainObject(client: PoolClient) {
  return client.query({ text: "EXPLAIN ANALYZE DELETE FROM items WHERE id = 1" });
}
