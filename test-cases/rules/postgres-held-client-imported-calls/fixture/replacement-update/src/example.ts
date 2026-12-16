import { Pool } from "pg";

const pool = new Pool();

function schedule() {
  return Promise.resolve().then(() => pool.query("select 1"));
}

export async function releasedFirst() {
  let client;
  for (let i = 0; i < 3; client.release(), await 0, client = await pool.connect(), i++) {
    if (!client) {
      client = await pool.connect();
      continue;
    }
    await 0;
    const pending = schedule();
  }
  client?.release();
}

export async function suspendedFirst() {
  let client;
  for (let i = 0; i < 3; await 0, client.release(), client = await pool.connect(), i++) {
    if (!client) {
      client = await pool.connect();
      continue;
    }
    await 0;
    const pending = schedule();
  }
  client?.release();
}
