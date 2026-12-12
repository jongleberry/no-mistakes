import { pool } from "./db";

export async function chained(url, done) {
  const client = await pool.connect();
  async function finish() {
    await client.query("select 1").then(() => fetch(url));
    client.release();
    await fetch(done);
  }
  await finish();
}

export async function fromArray(urls) {
  const client = await pool.connect();
  async function finish() {
    Array.from(urls, (url) => fetch(url));
    client.release();
  }
  await finish();
}

export async function eager() {
  const client = await pool.connect();
  function run() {
    return [1].map(() => pool.query("select 1"));
  }
  await run();
  client.release();
}

export async function lazy() {
  const client = await pool.connect();
  function run() {
    return [1].values().map(() => pool.query("select 1"));
  }
  const work = run();
  client.release();
  return Array.from(work);
}

async function prepare() {}

export async function after(url) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [url].map(async (item) => {
      await prepare();
      return fetch(item);
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function before(url) {
  const client = await pool.connect();
  async function finish() {
    const tasks = [url].map(async (item) => {
      await prepare();
      return fetch(item);
    });
    await Promise.all(tasks);
    client.release();
  }
  await finish();
}

export async function deferred(url, done) {
  const client = await pool.connect();
  async function finish() {
    client.query("select 1").then(() => fetch(url));
    client.release();
    await fetch(done);
  }
  await finish();
}
