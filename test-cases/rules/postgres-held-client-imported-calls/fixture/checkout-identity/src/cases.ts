import { pool } from "./db";

export async function rebound(replacement) {
  let client = await pool.connect();
  const original = client;
  client = replacement;
  await pool.query("select 1");
  original.release();
  await pool.query("select 2");
}

export async function skipped(flag, url) {
  const client = await pool.connect();
  async function finish() {
    do {
      if (flag) break;
      client.release();
    } while (false);
    await fetch(url);
  }
  await finish();
}

export async function benign(url) {
  const client = await pool.connect();
  function mark() {}
  async function finish() {
    mark();
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function intact(url) {
  const client = await pool.connect();
  const alias = client;
  alias.release();
  await fetch(url);
}

export async function always(flag, url) {
  const client = await pool.connect();
  async function finish() {
    do {
      client.release();
      if (flag) break;
    } while (false);
    await fetch(url);
  }
  await finish();
}

export async function continued(flag, url) {
  const client = await pool.connect();
  async function finish() {
    do {
      if (flag) continue;
      client.release();
    } while (false);
    await fetch(url);
  }
  await finish();
}

export async function lost(flag, replacement, url) {
  let client = await pool.connect();
  if (flag) client = replacement;
  client.release();
  await fetch(url);
}

export async function aliasHelper(url) {
  const client = await pool.connect();
  const alias = client;
  async function finish() {
    alias.release();
    await fetch(url);
  }
  await finish();
}
