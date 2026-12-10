import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const otherPool = new Pool({ host: "other.example.invalid" });

function a(p, recurse) {
  if (recurse) return b(p);
  return p.query("select 1");
}

function b(p) {
  return a(p, false);
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    await a(otherPool, false);
    return await b(pool);
  } finally {
    client.release();
  }
}
