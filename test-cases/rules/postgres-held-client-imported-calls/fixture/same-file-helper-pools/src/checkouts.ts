import { auditPool, pool } from "./db";

export async function unrelatedPoolHeld() {
  const client = await pool.connect();
  async function finish() {
    client.release();
    await pool.query("select 1");
  }
  const [auditClient, rows] = [await auditPool.connect(), await finish()];
  auditClient.release();
  return rows;
}

export async function samePoolStillHeld() {
  const client = await pool.connect();
  const other = await pool.connect();
  async function finish() {
    client.release();
    await pool.query("select 2");
  }
  const [auditClient, rows] = [await auditPool.connect(), await finish()];
  auditClient.release();
  other.release();
  return rows;
}

export async function externalNeedsEveryPool(url) {
  const client = await pool.connect();
  async function finish() {
    client.release();
    await fetch(url);
  }
  const [auditClient, rows] = [await auditPool.connect(), await finish()];
  auditClient.release();
  return rows;
}

export async function directControl() {
  const client = await pool.connect();
  await pool.query("select 3");
  client.release();
}
