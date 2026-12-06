import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id, flag) {
  const client = await pool.connect();
  try {
    for (const value of [id]) {
      if (flag) continue;
      else return value;
    }
    return await client.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
