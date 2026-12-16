import { pool } from "./db";

export async function safe(retry: boolean) {
  let client = await pool.connect();
  const original = client;
  const replacement = { release() {} };
  while (retry && (client = replacement)) {
    original.release();
    break;
  }
  client.release();
  await pool.query("safe");
}

export async function leak(retry: boolean) {
  let client = await pool.connect();
  const original = client;
  const replacement = { release() {} };
  while (retry && (client = replacement)) {
    break;
  }
  client.release();
  await pool.query("leak");
}

export async function unknown(retry: boolean, replacement) {
  let client = await pool.connect();
  const original = client;
  while (retry && (client = replacement)) {
    original.release();
    break;
  }
  client.release();
  await pool.query("unknown");
}
