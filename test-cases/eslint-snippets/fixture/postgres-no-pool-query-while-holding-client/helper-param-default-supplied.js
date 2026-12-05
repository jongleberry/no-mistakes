import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function read(result = pool.query("select 1")) {
  return result;
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    const existing = await client.query("select 1");
    return read(existing);
  } finally {
    client.release();
  }
}
