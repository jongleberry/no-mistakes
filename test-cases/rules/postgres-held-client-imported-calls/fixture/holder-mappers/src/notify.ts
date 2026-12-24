import { pool } from "./db";

export async function notify(url: string) {
  await fetch(url);
}

export async function loadOrder(id: string) {
  const { rows } = await pool.query("SELECT id FROM orders WHERE id = $1", [id]);
  return rows[0];
}
