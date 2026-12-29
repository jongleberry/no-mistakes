import pg from "other-driver";

const { Pool } = pg;
const pool = new Pool({ max: 1 });

export async function run() {
  const client = await pool.connect();
  await pool.query("SELECT 1");
  client.release();
}
