import { pool } from "./db";

export async function changed(x, other, replacement) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  function finish() { other.release(x = !x); }
  await finish();
  if (x) client.release();
  else alias.release();
  await pool.query("changed");
}

export async function unchanged(x, other, replacement) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  function finish() { other.release(x); }
  await finish();
  if (x) client.release();
  else alias.release();
  await pool.query("unchanged");
}

export async function alreadyLeaking(other, replacement) {
  const client = await pool.connect();
  function finish() { other.release(); }
  await finish();
  replacement.release();
  await pool.query("already leaking");
}

export async function overwritten(other, replacement) {
  const client = await pool.connect();
  let alias = client;
  function finish() { other.release(alias = replacement); }
  await finish();
  alias.release();
  await pool.query("overwritten");
}

export async function receiverCaptured(replacement) {
  let client = await pool.connect();
  function finish() { client.release(client = replacement); }
  await finish();
  await pool.query("receiver captured");
}
