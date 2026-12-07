import type { Pool } from "pg";
import { runLineQuery } from "./queries";

export async function loadLines(db: Pool, id: string) {
  return runLineQuery(db, id);
}
