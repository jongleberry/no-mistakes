import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const fallback = "cached";

function read(result = pool.query("select 1")) {
  return result;
}

function load(result = "cached") {
  return read(result);
}

function loadConst(result = fallback) {
  return read(result);
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    await load();
    return await loadConst();
  } finally {
    client.release();
  }
}
