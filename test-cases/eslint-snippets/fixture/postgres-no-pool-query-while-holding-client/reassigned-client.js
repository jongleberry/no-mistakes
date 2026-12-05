import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  let client = await pool.connect();
  const rows = await pool.query("select id from orders where id = $1", [id]);
  client = null;
  return rows;
}
