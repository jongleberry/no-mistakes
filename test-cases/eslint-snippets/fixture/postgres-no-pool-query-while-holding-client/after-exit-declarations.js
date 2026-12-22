import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export function afterReturnPool(id) {
  return run();
  async function run() {
    const client = await pool.connect();
    await pool.query("select id from orders where id = $1", [id]);
    client.release();
  }
}
