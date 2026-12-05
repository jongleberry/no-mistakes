import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  await (async () => {
    client.release();
    await pool.query("select 1");
  })();
}
