import { Pool } from "pg";

const primary = new Pool({ host: "primary.example.invalid" });
const secondary = new Pool({ host: "secondary.example.invalid" });

export async function loadOrder() {
  const holder = { pool: primary };
  ({ db: holder.pool } = { db: secondary });
  const client = await primary.connect();
  try {
    return await holder.pool.query("select 1");
  } finally {
    client.release();
  }
}
