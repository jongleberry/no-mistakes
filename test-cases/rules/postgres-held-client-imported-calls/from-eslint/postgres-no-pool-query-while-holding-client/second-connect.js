import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    const extra = await pool.connect();
    try {
      return await client.query("select id from orders where id = $1", [id]);
    } finally {
      extra.release();
    }
  } finally {
    client.release();
  }
}
