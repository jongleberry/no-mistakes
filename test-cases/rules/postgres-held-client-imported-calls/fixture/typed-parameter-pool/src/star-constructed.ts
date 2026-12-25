import { Pool } from "./named-pool-star";

const pool = new Pool();

export async function held() {
  const client = await pool.connect();
  await pool.query("SELECT 1");
  client.release();
}

export async function releasedFirst() {
  const client = await pool.connect();
  client.release();
  await pool.query("SELECT 1");
}
