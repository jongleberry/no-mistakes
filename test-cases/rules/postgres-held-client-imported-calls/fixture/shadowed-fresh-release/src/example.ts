import { Pool } from "pg";

const pool = new Pool();
const auditPool = new Pool();

export async function shadowed() {
  const auditClient = await auditPool.connect();
  const client = await pool.connect();
  async function finish() {
    try {
      auditClient.release();
      client.release();
      function auditClient() {}
    } finally {
      await pool.query("select 1");
    }
  }
  await finish();
}
