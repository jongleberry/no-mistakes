import { Pool } from "pg";
import { loadLines } from "./order-lines";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    return await loadLines(pool, id);
  } finally {
    client.release();
  }
}
