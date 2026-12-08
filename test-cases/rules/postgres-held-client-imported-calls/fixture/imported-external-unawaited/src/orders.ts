import { pool } from "./db";
import { notify } from "./notify";

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    notify(id);
  } finally {
    client.release();
  }
}
