import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await (fetch("https://example.invalid/orders"), client.query("select 1"));
    await (fetch("https://example.invalid/orders")
      ? client.query("select 1")
      : client.query("select 2"));
  } finally {
    client.release();
  }
}
