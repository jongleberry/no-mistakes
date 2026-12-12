import { pool } from "./db";

export async function cleanup(replacement) {
  const client = await pool.connect();
  let alias = client;
  try {
    await client.query("select 1");
  } finally {
    alias = replacement;
  }
  alias.release();
  await pool.query("select 2");
  client.release();
}

export async function block(alias) {
  const client = await pool.connect();
  {
    const alias = client;
    await alias.query("select 1");
  }
  alias.release();
  await pool.query("select 2");
  client.release();
}

export async function parameter(other, url) {
  const client = await pool.connect();
  const alias = client;
  async function finish(alias) {
    alias.release();
    await fetch(url);
  }
  await finish(other);
  alias.release();
}

export async function restored(replacement, url) {
  const client = await pool.connect();
  {
    const client = replacement;
    client.release();
  }
  client.release();
  await fetch(url);
}

export async function passed(url) {
  const client = await pool.connect();
  async function finish(connection) {
    connection.release();
    await fetch(url);
  }
  await finish(client);
}

export async function captured(client, url) {
  async function finish(connection) {
    connection.release();
    await fetch(url);
  }
  const run = finish.bind(null, client);
  {
    const client = await pool.connect();
    await run();
    client.release();
  }
}

export async function releaseArgument(url) {
  const client = await pool.connect();
  async function finish(connection) {
    connection.release(await fetch(url));
  }
  await finish(client);
}

export async function header(url) {
  const client = await pool.connect();
  async function finish() {
    while (await fetch(url)) break;
    client.release();
  }
  await finish();
}

export async function defaults(url) {
  const client = await pool.connect();
  async function finish(value = fetch(url)) {
    client.release();
  }
  await finish();
}

export async function queryAfterRelease() {
  const client = await pool.connect();
  async function finish() {
    client.release();
    await pool.query("select 1");
  }
  await finish();
}

export async function boundSpread(args) {
  async function finish(connection) {
    connection.release();
  }
  const run = finish.bind(null, ...args);
  await run();
}

export async function queryBeforeRelease() {
  const client = await pool.connect();
  async function finish() {
    await pool.query("select 1");
    client.release();
  }
  await finish();
}

export async function scheduled(url, done) {
  const client = await pool.connect();
  async function finish() {
    setTimeout(() => fetch(url), 0);
    client.release();
    await fetch(done);
  }
  await finish();
}
