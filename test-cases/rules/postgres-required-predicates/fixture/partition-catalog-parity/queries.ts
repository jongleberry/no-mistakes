import { query } from "@example/db";

export async function readPage(ownerId: string, cursor?: string) {
  const base = "SELECT id FROM events WHERE owner_id = $1";
  const window = cursor ? base + " AND id < $2" : base;
  return query(window + " ORDER BY id DESC LIMIT 20", cursor ? [ownerId, cursor] : [ownerId]);
}
