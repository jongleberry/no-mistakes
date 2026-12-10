import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const { release } = await pool.connect();
  try {
    return await pool.query("select 1");
  } finally {
    release();
  }
}
