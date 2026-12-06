import { Pool } from "pg";

let pool = new Pool({ host: "orders.example.invalid" });
pool = new Pool({ host: "audit.example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
