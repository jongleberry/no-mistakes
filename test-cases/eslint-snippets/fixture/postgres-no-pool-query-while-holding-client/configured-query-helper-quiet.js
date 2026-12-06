import { Pool } from "pg";
import { loadHeldLines } from "./order-lines";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const rows = await loadHeldLines(pool);
  return { rows, next: await pool.query("select 1") };
}
