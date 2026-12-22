import { Pool } from "pg";
import { beginTransaction, openCustomTransaction } from "./db";

const pool = new Pool({ host: "example.invalid" });
const noop = () => {};
const afterCommit = () => {};
const cleanup = () => {};

export async function forOfCommitClean(ids: string[], url: string) {
  const tx = await beginTransaction();
  for (const id of ids) {
    await tx("SELECT $1", [id]);
    await tx.commit();
    break;
  }
  await fetch(url);
}

export async function whileCommitClean(hasMore: () => boolean, url: string) {
  const tx = await beginTransaction();
  while (hasMore()) {
    await tx("SELECT 1");
    await tx.commit();
    break;
  }
  await fetch(url);
}

export async function switchCommitClean(mode: string, url: string) {
  const tx = await beginTransaction();
  switch (mode) {
    case "a":
      await tx.commit();
      break;
    default:
      await tx("SELECT 2");
  }
  await fetch(url);
}

export async function labelCommitClean(flag: boolean, url: string) {
  const tx = await beginTransaction();
  work: {
    await tx("SELECT 1");
    await tx.commit();
    if (flag) break work;
  }
  await fetch(url);
}

export async function customEndMethodInLoopClean(ids: string[], url: string) {
  const tx = await openCustomTransaction();
  for (const id of ids) {
    await tx("SELECT $1", [id]);
    await tx.finish();
    break;
  }
  await fetch(url);
}

export async function awaitedRollbackCatchClean(url: string) {
  const tx = await beginTransaction();
  await tx("SELECT 1");
  await tx.rollback().catch(noop);
  await fetch(url);
}

export async function awaitedCommitThenFinallyClean(url: string) {
  const tx = await beginTransaction();
  await tx("SELECT 1");
  await tx.commit().then(afterCommit).finally(cleanup);
  await fetch(url);
}

export async function poolConnectBarrierPreservedClean(ids: string[], mode: string, url: string) {
  const c1 = await pool.connect();
  for (const id of ids) {
    await c1.query("SELECT $1", [id]);
  }
  await fetch(url);
  c1.release();

  const c2 = await pool.connect();
  switch (mode) {
    default:
      await c2.query("SELECT 1");
  }
  await fetch(url);
  c2.release();

  const c3 = await pool.connect();
  done: {
    await c3.query("SELECT 1");
    break done;
  }
  await fetch(url);
  c3.release();
}
