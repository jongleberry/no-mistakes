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
