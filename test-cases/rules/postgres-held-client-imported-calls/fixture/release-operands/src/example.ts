import { Pool } from "pg";

const pool = new Pool();

function schedule() {
  return Promise.resolve().then(() => pool.query("select 1"));
}

export async function released(error) {
  const client = await pool.connect();
  const pending = schedule();
  await client.release(error);
  await pending;
}

export async function* yielded(error) {
  const client = await pool.connect();
  const pending = schedule();
  yield client.release(error);
  await pending;
}

export async function iterated(error, items) {
  const client = await pool.connect();
  const pending = schedule();
  for await (const item of (client.release(error), items)) {}
  await pending;
}

export async function stillHeld(error) {
  const client = await pool.connect();
  const pending = schedule();
  await client.release(await error);
  await pending;
}
