// no-mistakes-disable-file postgres-no-pool-query-while-holding-client
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
