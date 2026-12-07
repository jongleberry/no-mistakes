import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const db = pool;

export async function loadOrder(id) {
  const client = await db.connect();
  try {
    return await db.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
