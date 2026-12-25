// The helper is configured by package name and imported here by path.
import { withTx } from "../packages/tx";
import { pool } from "./db";

export async function relative(url: string) {
  await withTx(pool, async () => {
    await fetch(url);
    await pool.query("SELECT 1");
  });
}
