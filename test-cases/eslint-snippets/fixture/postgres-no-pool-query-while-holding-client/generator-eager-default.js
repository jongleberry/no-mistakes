import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function* rows(result = pool.query("select 1")) {
  yield await result;
}

export async function loadOrder() {
  const client = await pool.connect();
  let iter;
  try {
    iter = rows();
  } finally {
    client.release();
  }
  return iter.next();
}
