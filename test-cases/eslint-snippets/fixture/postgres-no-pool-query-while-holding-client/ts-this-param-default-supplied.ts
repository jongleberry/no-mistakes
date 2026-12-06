import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function read(result = pool.query("select 1")) {
  return result;
}

function load(this: void, result: unknown = undefined, limit = 10) {
  void limit;
  return read(result);
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await load("cached");
  } finally {
    client.release();
  }
}
