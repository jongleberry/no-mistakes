import type { Pool } from "pg";
import { loadLines } from "./load";

export async function releasedFirst(db: Pool) {
  const client = await db.connect();
  client.release();
  await db.query("SELECT 1");
}

export async function clientQueries(db: Pool) {
  const client = await db.connect();
  try {
    await client.query("SELECT 1");
  } finally {
    client.release();
  }
}

export async function twoPools(primary: Pool, replica: Pool) {
  const client = await primary.connect();
  try {
    await replica.query("SELECT 1");
    await loadLines(replica);
  } finally {
    client.release();
  }
}

export async function noCheckout(db: Pool) {
  await db.query("SELECT 1");
}
