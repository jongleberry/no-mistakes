import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function loadLines(id) {
  return pool.query("select id from order_lines where order_id = $1", [id]);
}

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    return await loadLines(id);
  } finally {
    client.release();
  }
}
