import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function read(result = pool.query("select 1")) {
  return result;
}

function load(result) {
  return read(result);
}

export async function loadOrder(maybeResult) {
  const client = await pool.connect();
  try {
    await load();
    return await load(maybeResult);
  } finally {
    client.release();
  }
}
