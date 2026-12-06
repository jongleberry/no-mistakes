import { Pool } from "pg";
import { loadHeldLines } from "./order-lines";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await loadHeldLines(pool);
  try {
    return await pool.query("select 1");
  } finally {
    client.release();
  }
}
