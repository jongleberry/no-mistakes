import { withTransaction } from "@example/transactions";
import { Pool } from "pg";

const pool = new Pool();

function schedule() {
  return Promise.resolve().then(() => pool.query("select 1"));
}

export async function released() {
  const client = await pool.connect();
  async function finish() {
    const pending = schedule();
    client.release();
    await pending;
  }
  await finish();
}

export async function held() {
  const client = await pool.connect();
  async function finish() {
    const pending = schedule();
    await pending;
    client.release();
  }
  await finish();
}

async function notify(client, url) {
  const pending = Promise.resolve().then(() => fetch(url));
  await client.query("select 1");
}

async function joined(url) {
  const pending = Promise.resolve().then(() => fetch(url));
  await pending;
}

async function deferred(client) {
  const pending = Promise.resolve().then(() => pool.query("select 1"));
  await client.query("select 1");
}

export async function requests(url) {
  await withTransaction(pool, async client => {
    await notify(client, url);
    await joined(url);
    await deferred(client);
  });
}
