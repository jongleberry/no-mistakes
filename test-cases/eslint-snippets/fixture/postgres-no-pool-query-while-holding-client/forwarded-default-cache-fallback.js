import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function read(result = pool.query("select 1")) {
  return result;
}

function load(cache, result = cache.get("item")) {
  return read(result);
}

export async function loadOrder(cache) {
  const client = await pool.connect();
  try {
    return await load(cache);
  } finally {
    client.release();
  }
}
