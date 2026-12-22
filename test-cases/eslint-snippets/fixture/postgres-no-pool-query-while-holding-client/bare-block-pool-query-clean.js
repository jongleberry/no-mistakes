import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function queryAfterBareBlockClean(id) {
  {
    const client = await pool.connect();
    await client.query("select id from orders where id = $1", [id]);
    client.release();
  }
  await pool.query("select id from orders where id = $1", [id]);
}
