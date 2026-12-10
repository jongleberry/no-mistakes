import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function read(result = pool.query("select 1")) {
  return result;
}

function load(id) {
  void id;
  return read();
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await load(42);
  } finally {
    client.release();
  }
}
