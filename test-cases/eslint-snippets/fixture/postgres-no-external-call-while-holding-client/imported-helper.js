import { Pool } from "pg";
import { notify } from "./notify";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    return await notify(id);
  } finally {
    client.release();
  }
}
