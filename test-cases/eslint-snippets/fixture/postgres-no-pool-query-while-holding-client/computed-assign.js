import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  const cache = {};
  try {
    cache[(await pool.query("select id from orders")).rows[0].id] = 1;
    return cache;
  } finally {
    client.release();
  }
}
