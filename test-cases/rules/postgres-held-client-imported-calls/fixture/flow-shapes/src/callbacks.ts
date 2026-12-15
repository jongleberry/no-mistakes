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

export async function returned(url) {
  const client = await pool.connect();
  function finish() {
    return Promise.all([url].map(async item => {
      await prepare();
      return fetch(item);
    }));
  }
  await finish();
  client.release();
}

export async function initialized(url) {
  const client = await pool.connect();
  async function finish() {
    const tasks = Array.from([url], async item => {
      const request = await prepare(item);
      return fetch(request);
    });
    client.release();
    await Promise.all(tasks);
  }
  await finish();
}

export async function releasedInside(url) {
  const client = await pool.connect();
  async function finish() {
    await client.query("select 1").then(() => {
      client.release();
      return fetch(url);
    });
  }
  await finish();
}

export async function spread(ids) {
  const client = await pool.connect();
  function run() {
    return [...ids].map(() => pool.query("select 1"));
  }
  await run();
  client.release();
}

export async function last() {
  const client = await pool.connect();
  function run() {
    return [1].findLast(() => pool.query("select 1"));
  }
  await run();
  client.release();
}

export async function outside() {
  const client = await pool.connect();
  async function finish() {
    await pool.query("select 1").then(() => {
      client.release();
      return pool.query("select 2");
    });
  }
  await finish();
}

export async function joinedFrom(url) {
  const client = await pool.connect();
  async function finish() {
    const tasks = Array.from([url], async item => {
      const request = await prepare(item);
      return fetch(request);
    });
    await Promise.all(tasks);
    client.release();
  }
  await finish();
}

function schedule() {
  return Promise.resolve().then(() => pool.query("select 1"));
}

export async function detached() {
  const client = await pool.connect();
  schedule();
  client.release();
}

export async function joined() {
  const client = await pool.connect();
  await schedule();
  client.release();
}

async function other() {}

export async function joinedLater() {
  const client = await pool.connect();
  const pending = schedule();
  await pending;
  client.release();
}

export async function releasedFirst() {
  const client = await pool.connect();
  const pending = schedule();
  client.release();
  await pending;
}

export async function suspendedWhilePending() {
  const client = await pool.connect();
  const pending = schedule();
  await other();
  client.release();
  await pending;
}

export async function branchJoins(cond) {
  const client = await pool.connect();
  const pending = schedule();
  if (cond) {
    await pending;
    client.release();
  } else {
    client.release();
  }
}

export async function branchReleases(cond) {
  const client = await pool.connect();
  const pending = schedule();
  if (cond) {
    client.release();
  } else {
    client.release();
  }
  await pending;
}

export async function uncertainJoin(cond) {
  const client = await pool.connect();
  const pending = schedule();
  await (cond ? pending : other());
  client.release();
}

export async function aliasDuring() {
  const client = await pool.connect();
  const pending = schedule();
  const alias = pending;
  await alias;
  client.release();
}

export async function aliasAfter() {
  const client = await pool.connect();
  const pending = schedule();
  const alias = pending;
  client.release();
  await alias;
}
