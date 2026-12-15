import { pool } from "./db";

export async function correlatedRelease(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  if (x) {
    b.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/released");
}

export async function leakingPath(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  if (x) {
    b.release();
  }
  await fetch("https://example.invalid/leaked");
}

export async function reassignedCondition(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  x = !x;
  if (x) {
    b.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/reassigned");
}
