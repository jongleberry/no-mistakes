import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

function read(x = pool.query("select 1")) {
  return x;
}

function inner(x, y = read(x)) {
  return y;
}

function outer(cache, x) {
  return inner(x, cache);
}

export async function loadOrder(args) {
  const client = await pool.connect();
  try {
    return await outer("cached", ...args);
  } finally {
    client.release();
  }
}
