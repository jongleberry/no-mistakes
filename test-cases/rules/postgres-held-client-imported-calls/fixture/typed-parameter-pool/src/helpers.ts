import type { Pool } from "pg";
import { loadLines } from "./load";
import { withTransaction } from "./tx";

export async function transaction(db: Pool, url: string) {
  await withTransaction(db, async () => {
    await db.query("SELECT 1");
    await loadLines(db);
    await fetch(url);
  });
}

export async function unknownPool(db: Pool, url: string, pick: () => Pool) {
  await withTransaction(pick(), async () => {
    await db.query("SELECT 1");
    await fetch(url);
  });
}

export async function reassigned(db: Pool, other: Pool, url: string) {
  db = other;
  const client = await db.connect();
  try {
    await db.query("SELECT 1");
    await fetch(url);
  } finally {
    client.release();
  }
}
