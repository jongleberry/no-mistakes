import { Pool } from "pg";
import { beginTransaction } from "./db";

const pool = new Pool({ host: "example.invalid" });

export function afterReturn(url: string) {
  return run();
  async function run() {
    const client = await pool.connect();
    await fetch(url);
    client.release();
  }
}

export function afterThrow(url: string) {
  throw new Error("stop");
  async function run() {
    const client = await pool.connect();
    await fetch(url);
    client.release();
  }
}

export function afterExitingBlock(url: string) {
  {
    return;
  }
  async function run() {
    const client = await pool.connect();
    await fetch(url);
    client.release();
  }
  class Worker {
    async execute() {
      const client = await pool.connect();
      await fetch(url);
      client.release();
    }
  }
  return Worker;
}

export async function afterExitingBranches(flag: boolean, url: string) {
  await using tx = await beginTransaction();
  if (flag) {
    await tx.commit();
    return;
  } else {
    await tx.rollback();
    throw new Error("abort");
  }
  async function hoisted() {
    const client = await pool.connect();
    await fetch(url);
    client.release();
  }
  void hoisted;
}
