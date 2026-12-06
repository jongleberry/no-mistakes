import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function defaultFallback() {
  return "cached";
}

function read(fn = pool.query("select 1")) {
  return fn;
}

function load(fn = defaultFallback) {
  return read(fn);
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await load();
  } finally {
    client.release();
  }
}
