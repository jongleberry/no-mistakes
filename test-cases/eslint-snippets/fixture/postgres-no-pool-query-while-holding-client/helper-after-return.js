import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function read() {
  return 0;
  pool.query("select 1");
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return read();
  } finally {
    client.release();
  }
}
