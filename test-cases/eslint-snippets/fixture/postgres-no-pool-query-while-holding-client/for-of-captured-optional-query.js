import { Pool } from "pg";

const pool = new Pool();

export async function runWithLoopCapturedPool() {
  for (const db of [pool]) {
    async function inner() {
      const client = await pool.connect();
      try {
        await db?.query("select 1");
      } finally {
        client.release();
      }
    }
    await inner();
  }
}
