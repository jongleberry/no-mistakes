import * as pg from "other-driver";

const { Pool: Database } = pg;
const pool = new Database({ max: 1 });

export async function run() {
  const client = await pool.connect();
  await fetch("https://example.invalid/");
  client.release();
}
