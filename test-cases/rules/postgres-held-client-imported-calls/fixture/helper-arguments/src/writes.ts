import { pool } from "./db";

export async function shadowedWriteLeak(x, replacement) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  {
    let alias;
    x = !x;
  }
  if (x) client.release();
  else alias.release();
  await fetch("https://example.invalid/shadowedWriteLeak");
}

export async function whileTestWriteLeak(x, replacement) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  while ((x = !x) && false) {}
  if (x) client.release();
  else alias.release();
  await fetch("https://example.invalid/whileTestWriteLeak");
}

export async function releaseArgumentWriteLeak(x, replacement, other) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  other.release(x = !x);
  if (x) client.release();
  else alias.release();
  await fetch("https://example.invalid/releaseArgumentWriteLeak");
}
