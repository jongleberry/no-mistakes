import { begin } from "./db";
export async function work(pool, args) {
  const client = await begin(...args);
  await pool.query("select 1");
  client.release();
}
export function known(pool, args) { return begin(pool, ...args); }
