import { pool } from "./db";
import { send } from "./send";

export async function direct(url) {
  const client = await pool.connect();
  client.release(await fetch(url));
  await fetch(url);
}

export async function alias() {
  const client = await pool.connect();
  const original = client;
  original.release(await pool.query("select 1"));
  await pool.query("select 2");
}

export async function failed(url) {
  const client = await pool.connect();
  try {
    client.release(await fetch(url));
  } catch {
    await pool.query("select 1");
    client.release();
  }
}

function request(url) {
  return fetch(url);
}

export async function named(urls, done) {
  const client = await pool.connect();
  async function finish() {
    await Promise.all(urls.map(request));
    client.release();
    await fetch(done);
  }
  await finish();
}

export async function imported(urls, done) {
  const client = await pool.connect();
  async function finish() {
    await Promise.all(urls.map(send));
    client.release();
    await fetch(done);
  }
  await finish();
}

export async function nested(urls, done) {
  const client = await pool.connect();
  function request() {
    return pool.query("select 1");
  }
  async function finish() {
    await Promise.all(urls.map(request));
    client.release();
    await fetch(done);
  }
  await finish();
}

export async function harmless(urls, done) {
  const client = await pool.connect();
  function request(value) {
    return value;
  }
  async function finish() {
    await Promise.all(urls.map(request));
    client.release();
    await fetch(done);
  }
  await finish();
}

async function visit(value) {
  if (value) [value.child].map(visit);
  await Promise.resolve();
}

export async function recursive(tree) {
  const client = await pool.connect();
  await visit(tree);
  client.release();
}

export async function literal(url) {
  const client = await pool.connect();
  try {
    client.release(true);
  } finally {
    await fetch(url);
  }
}

export async function replacement(urls) {
  const client = await pool.connect();
  function send(url) {
    return fetch(url);
  }
  send = (url) => url;
  async function finish() {
    await Promise.all(urls.map(send));
  }
  await finish();
  client.release();
}

async function* generate(url) {
  await fetch(url);
}

export async function unused(url) {
  const client = await pool.connect();
  function create() {
    return [url].map(generate);
  }
  await create();
  client.release();
}
