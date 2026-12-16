import { pool } from "./db";

export async function throwWrite(x, replacement, other) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  try { let alias; throw (x = !x, 0); } catch {}
  if (x) client.release();
  else alias.release();
  await pool.query("throwWrite");
}

export async function throwWriteLocal(x, replacement, other) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  try { let alias, x = true; throw (x = !x, 0); } catch {}
  if (x) client.release();
  else alias.release();
  await pool.query("throwWriteLocal");
}

export async function iterableWrite(x, replacement, other) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  { let alias; for (const k in (x = !x, {})) {} }
  if (x) client.release();
  else alias.release();
  await pool.query("iterableWrite");
}

export async function iterableWriteLocal(x, replacement, other) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  { let alias, x = true; for (const k in (x = !x, {})) {} }
  if (x) client.release();
  else alias.release();
  await pool.query("iterableWriteLocal");
}

export async function missingDefault(x, replacement, other) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  other.release(((unused = (x = !x)) => 0)());
  if (x) client.release();
  else alias.release();
  await pool.query("missingDefault");
}

export async function providedDefault(x, replacement, other) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  other.release(((unused = (x = !x)) => 0)(1));
  if (x) client.release();
  else alias.release();
  await pool.query("providedDefault");
}

export async function nestedLocal(x, replacement, other) {
  const client = await pool.connect();
  let alias = client;
  if (x) alias = replacement;
  other.release((() => { { let x; x = true; } })());
  if (x) client.release();
  else alias.release();
  await pool.query("nestedLocal");
}
