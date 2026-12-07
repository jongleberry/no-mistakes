import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function read(db, result = db.query("select 1")) {
  return result;
}

function load(db, result) {
  return read(db, result);
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await load(pool, "cached");
  } finally {
    client.release();
  }
}
