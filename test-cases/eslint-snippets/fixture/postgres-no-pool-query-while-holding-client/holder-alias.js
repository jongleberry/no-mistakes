import { Pool } from "pg";

export async function loadOrder() {
  const holder = { pool: new Pool({ host: "example.invalid" }) };
  const client = await holder.pool.connect();
  const alias = holder.pool;
  try {
    return await alias.query("select 1");
  } finally {
    client.release();
  }
}
