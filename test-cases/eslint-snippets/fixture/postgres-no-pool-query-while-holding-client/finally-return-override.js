import { Pool } from "pg";

const pool = new Pool({ host: "orders.example.invalid" });
const fallback = { query: async () => ({ rows: [] }) };

function get() {
  try {
    return pool;
  } finally {
    return fallback;
  }
}

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    return await get().query("select 1 where $1", [id]);
  } finally {
    client.release();
  }
}
