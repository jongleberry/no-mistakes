import { Pool } from "pg";
import { beginTransaction } from "./db";

const pool = new Pool({ host: "example.invalid" });

export function afterReturnClean(url: string) {
  return run();
  async function run() {
    const client = await pool.connect();
    client.release();
    await fetch(url);
  }
}

export async function unreachableFetchAfterReturnClean(url: string) {
  const tx = await beginTransaction();
  return tx;
  await fetch(url);
  async function hoistedClean() {
    const client = await pool.connect();
    client.release();
    await fetch(url);
  }
  class WorkerClean {
    async execute() {
      const client = await pool.connect();
      client.release();
      await fetch(url);
    }
  }
  void hoistedClean;
  void WorkerClean;
}
