import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function visit(fn, n) {
  if (n > 0) await fn(fn, n - 1);
  await fetch("https://example.invalid/orders");
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await visit(visit, 3);
  } finally {
    client.release();
  }
}
