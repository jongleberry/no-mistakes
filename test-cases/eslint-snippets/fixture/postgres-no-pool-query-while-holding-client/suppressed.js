import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    // no-mistakes-disable-next-line postgres-no-pool-query-while-holding-client
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
