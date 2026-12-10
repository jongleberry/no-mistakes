import { pool } from "./db";

export async function queryWhileHeld(id: string) {
  const client = await pool.connect();
  try {
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}

export async function queryAfterRelease(id: string) {
  const client = await pool.connect();
  try {
    await client.query("select 1");
  } finally {
    client.release();
  }
  return pool.query("select id from orders where id = $1", [id]);
}

export async function queryOnOneBranch(id: string, cond: boolean) {
  const client = await pool.connect();
  if (cond) {
    client.release();
  }
  return pool.query("select id from orders where id = $1", [id]);
}

export async function queryAfterBothRelease(id: string, cond: boolean) {
  const client = await pool.connect();
  if (cond) {
    client.release();
  } else {
    client.release();
  }
  return pool.query("select id from orders where id = $1", [id]);
}

export async function queryAfterLoop(id: string, cond: boolean) {
  const client = await pool.connect();
  while (cond) {
    client.release();
  }
  return pool.query("select id from orders where id = $1", [id]);
}

export async function fetchInTry(id: string) {
  const client = await pool.connect();
  try {
    await fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}

export async function publishOrder(url: string) {
  const client = await pool.connect();
  async function publish() {
    client.release();
    await fetch(url);
  }
  await publish();
}
