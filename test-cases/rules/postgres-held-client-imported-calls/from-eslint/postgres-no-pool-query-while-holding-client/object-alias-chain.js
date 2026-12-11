import { Pool } from "pg";

export async function loadOrder() {
  const holder = { pool: new Pool({ host: "example.invalid" }) };
  const alias = holder;
  const client = await holder.pool.connect();
  try {
    return await alias.pool.query("select 1");
  } finally {
    client.release();
  }
}
