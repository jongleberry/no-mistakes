import { pool } from "./db";

export async function writeAlias(x: boolean, other: any) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) a = null;
  else b = null;
  { let x = true; a = other; }
  if (x) b.release();
  else a.release();
  await fetch("https://example.invalid/writeAlias");
}

export async function writeKey(x: boolean, other: any) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) a = alternate;
  else b = alternate;
  { let a, b; x = !x; }
  if (x) b.release();
  else a.release();
  await fetch("https://example.invalid/writeKey");
}

export async function breakAlias(x: boolean, other: any) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) a = null;
  else b = null;
  done: { let x = true; a = other; break done; }
  if (x) b.release();
  else a.release();
  await fetch("https://example.invalid/breakAlias");
}

export async function breakKey(x: boolean, other: any) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) a = alternate;
  else b = alternate;
  done: { let a, b; x = !x; break done; }
  if (x) b.release();
  else a.release();
  await fetch("https://example.invalid/breakKey");
}

export async function argument(x: boolean, other: any) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) a = alternate;
  else b = alternate;
  other.release(x = !x);
  if (x) b.release();
  else a.release();
  await fetch("https://example.invalid/argument");
}

export async function loop(x: boolean, other: any) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) a = alternate;
  else b = alternate;
  while ((x = !x) && false) {}
  if (x) b.release();
  else a.release();
  await fetch("https://example.invalid/loop");
}

export async function control(x: boolean, other: any) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) a = null;
  else b = null;
  { let x = true; x = false; }
  if (x) b.release();
  else a.release();
  await fetch("https://example.invalid/control");
}

export async function nestedControl(x: boolean, other: any) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) a = null;
  else b = null;
  { let a, b; { let x = true; x = false; } }
  if (x) b.release();
  else a.release();
  await fetch("https://example.invalid/nestedControl");
}

// Releasing this stand-in must leave the real checkout held through fetch.
const alternate = { release: () => undefined };
