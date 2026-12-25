import { Pool } from "./pg-star";

// Not followed: `new Pool()` through `export *` from the package itself.
const pool = new Pool();

export async function held() {
  const client = await pool.connect();
  await pool.query("SELECT 1");
  client.release();
}
