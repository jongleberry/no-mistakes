import type { Pool } from "@example/pg";

export async function loadLines(db: Pool, id: string) {
  return db.connect();
}
