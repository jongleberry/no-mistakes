import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const query = pool.query;

function load() {
  return query("select 1");
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await load();
  } finally {
    client.release();
  }
}
