import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function load(method) {
  return pool[method]("select 1");
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await load("query");
  } finally {
    client.release();
  }
}
