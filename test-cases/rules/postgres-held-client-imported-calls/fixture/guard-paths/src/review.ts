import { pool } from "./db";

export async function staticBoundary(x, replacement) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  (() => {
    class Scratch { static { var x; } }
    x = !x;
  })();
  if (x) client.release();
  else alias.release();
  await pool.query("static boundary");
}

export async function staticLocal(x, replacement) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  (() => {
    class Scratch { static { var x; x = true; } }
  })();
  if (x) client.release();
  else alias.release();
  await pool.query("static local");
}

export async function sameCheckout() {
  let client = await pool.connect();
  const original = client;
  const args = [(client = original)];
  client.release();
  await pool.query("same checkout");
}

export async function changedSource(replacement) {
  let client = await pool.connect();
  let original = client;
  const args = [(original = replacement), (client = original)];
  client.release();
  await pool.query("changed source");
}

export async function beforeStore(prepareReplacement) {
  const client = await pool.connect();
  let alias = client;
  try {
    client.release(alias = prepareReplacement());
  } catch {
    alias.release();
    await pool.query("before store");
  }
}

export async function afterStore(replacement, validate) {
  const client = await pool.connect();
  let alias = client;
  try {
    client.release(alias = replacement, validate());
  } catch {
    alias.release();
    await pool.query("after store");
  }
}

export async function unrelatedThrow() {
  const client = await pool.connect();
  let alias = client;
  const other = { release() { throw new Error("unrelated"); } };
  const replacement = { release() {} };
  try {
    other.release(alias = replacement);
  } catch {
    alias.release();
    await pool.query("unrelated throw");
  }
}
