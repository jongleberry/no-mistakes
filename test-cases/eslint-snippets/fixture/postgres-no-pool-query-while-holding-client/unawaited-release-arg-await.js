import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(shouldDestroy) {
  const client = await pool.connect();
  async function cleanup() {
    client.release(await shouldDestroy());
  }
  cleanup();
  return await pool.query("select 1");
}
