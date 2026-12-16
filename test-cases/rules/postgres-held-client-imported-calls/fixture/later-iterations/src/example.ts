import { Pool } from "pg";

const pool = new Pool();

function schedule() {
  return Promise.resolve().then(() => pool.query("select 1"));
}

export async function repeated(items) {
  const client = await pool.connect();
  for (const item of items) {
    await item;
    const pending = schedule();
  }
  client.release();
}

export async function* yielded(items) {
  const client = await pool.connect();
  for (const item of items) {
    yield item;
    const pending = schedule();
  }
  client.release();
}

export async function iterated(items) {
  const client = await pool.connect();
  for await (const item of items) {
    const pending = schedule();
  }
  client.release();
}

export async function released(items) {
  for (const item of items) {
    const client = await pool.connect();
    await item;
    const pending = schedule();
    client.release();
  }
}

export async function acquiredInside(items) {
  let client;
  for await (const item of items) {
    if (!client) client = await pool.connect();
    const pending = schedule();
  }
  client?.release();
}

export async function releasedBeforePolling(items) {
  for await (const item of items) {
    const client = await pool.connect();
    const pending = schedule();
    client.release();
  }
}

export async function exitReleased(items) {
  let client;
  for await (const item of items) {
    if (!client) client = await pool.connect();
    if (item.done) {
      const pending = schedule();
      client.release();
      return;
    }
  }
  client?.release();
}

export async function acquiredInUpdate() {
  let client;
  for (let i = 0; i < 3; i++, client = await pool.connect()) {
    if (client) {
      await 0;
      const pending = schedule();
    }
  }
  client?.release();
}

export async function releasedInUpdate() {
  let client;
  for (let i = 0; i < 2; client.release(), i++) {
    await 0;
    client = await (pool.connect());
    const pending = schedule();
  }
}
