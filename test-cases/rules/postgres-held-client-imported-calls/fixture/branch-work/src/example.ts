import { pool } from "./db";

function schedule() {
  return Promise.resolve().then(() => pool.query("scheduled"));
}

export async function detached(flag) {
  const client = await pool.connect();
  const first = schedule();
  const second = schedule();
  client.release();
  if (flag) await first;
  else await second;
  await first;
  await second;
}

export async function joined() {
  const client = await pool.connect();
  const task = schedule();
  await task;
  client.release();
}
