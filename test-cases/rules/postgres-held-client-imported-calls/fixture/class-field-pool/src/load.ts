import type { Pool } from "pg";

export async function loadLines(db: Pool) {
  return db.query("SELECT 1");
}
