import { pool } from "./db";

export async function object(other) {
  const client = await pool.connect();
  {
    const { client } = other;
    client.release();
  }
  await pool.query("select 1");
  client.release();
  await pool.query("select 2");
}

export async function nested(other) {
  const client = await pool.connect();
  {
    const [{ item: [client] }] = other;
    client.release();
    await pool.query("select 3");
  }
  client.release();
}

export async function loop(others, skip) {
  const client = await pool.connect();
  for (const client of others) {
    client.release();
    await pool.query("select 4");
    if (skip) continue;
    break;
  }
  await pool.query("select 5");
  client.release();
  await pool.query("select 6");
}

export async function checkedOut() {
  {
    var client = await pool.connect();
  }
  await pool.query("select 7");
  client.release();
  await pool.query("select 8");
}

export async function released(url) {
  const client = await pool.connect();
  {
    var alias = client;
  }
  alias.release();
  await fetch(url);
}

export async function changed(other) {
  const client = await pool.connect();
  var alias = client;
  alias = other;
  alias.release();
  await pool.query("select 9");
  client.release();
}

export async function heads(other, keys) {
  const client = await pool.connect();
  for (let client = other; client; client = null) {
    client.release();
    await pool.query("select 10");
  }
  for (const client in keys) {
    await pool.query("select 11");
  }
  client.release();
}

export async function branch(other, replace) {
  const client = await pool.connect();
  var alias = client;
  if (replace) alias = other;
  alias.release();
  await pool.query("select 12");
  client.release();
}

export async function loopAlias() {
  const client = await pool.connect();
  const saved = client;
  for (let client = saved; client; client = null) {
    client.release();
    await pool.query("select 13");
  }
}

export async function iteration(others) {
  const client = await pool.connect();
  var current = client;
  for (var current of others) {
    current.release();
    await pool.query("select 14");
  }
  client.release();
}

export async function assigned(others) {
  const client = await pool.connect();
  let alias = client;
  for (alias of others) {
    alias.release();
    await pool.query("select 15");
  }
  client.release();
}
