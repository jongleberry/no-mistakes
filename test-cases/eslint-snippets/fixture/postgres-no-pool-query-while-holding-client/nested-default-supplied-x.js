import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function read(x = pool.query("select 1")) {
  return x;
}

function load(x, y = read(x)) {
  return y;
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await load("cached");
  } finally {
    client.release();
  }
}
