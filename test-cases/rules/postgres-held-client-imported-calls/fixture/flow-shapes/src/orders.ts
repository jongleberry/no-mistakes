import { withTransaction } from "@example/transactions";
import axios from "axios";
import Redis from "ioredis";
import { auditPool, pool } from "./db";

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

export async function fetchInFinallyAfterReturn(url: string) {
  const client = await pool.connect();
  try {
    return 1;
  } finally {
    await fetch(url);
    client.release();
  }
}

export async function fetchInCatchBeforeRelease(url: string) {
  const client = await pool.connect();
  try {
    await client.query("select 1");
    client.release();
  } catch {
    await fetch(url);
    client.release();
  }
}

export async function queryInFinallyOnRejection() {
  const client = await pool.connect();
  try {
    await client.query("select 1");
    client.release();
  } finally {
    await pool.query("select 2");
  }
  return pool.query("select 3");
}

export async function queryInCatchAfterAssignment() {
  let client;
  try {
    client = await pool.connect();
    await client.query("select 1");
    client.release();
  } catch {
    await pool.query("select 2");
  }
}

export async function queryAfterSwitch(choice: string) {
  const client = await pool.connect();
  switch (choice) {
    case "release":
      client.release();
      break;
    default:
      break;
  }
  await pool.query("select 1");
  client.release();
}

export async function queryAfterBreak(skipRelease: boolean) {
  const client = await pool.connect();
  do {
    if (skipRelease) break;
    client.release();
  } while (false);
  return pool.query("select 1");
}

export async function externalBeforeHelperRelease(url: string) {
  const client = await pool.connect();
  async function notify() {
    await fetch(url);
  }
  async function finish() {
    await notify();
    client.release();
  }
  await finish();
}

export async function externalAfterCompletedRelease(url: string) {
  const client = await pool.connect();
  async function finish() {
    client.release();
  }
  await finish();
  await fetch(url);
}

const redis = new Redis();

export async function sdkBeforeHelperRelease(url: string) {
  const client = await pool.connect();
  async function finish() {
    await axios(url);
    client.release();
  }
  await finish();
}

export async function redisBeforeHelperRelease() {
  const client = await pool.connect();
  async function finish() {
    await redis.set("order", "1");
    client.release();
  }
  await finish();
}

export async function helperReleasesOnlyExplicitClient(url: string) {
  await withTransaction(pool, async () => {
    const client = await auditPool.connect();
    async function publish() {
      client.release();
      await pool.query("select 1");
      await fetch(url);
    }
    await publish();
  });
}

export async function fetchInCondition(url: string) {
  const client = await pool.connect();
  if ((await fetch(url)).ok) client.release();
  else client.release();
}
