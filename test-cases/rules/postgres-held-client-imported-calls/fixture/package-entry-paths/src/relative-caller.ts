import { beginTx, withTx } from "../packages/tx";
import { pool } from "./db";

export async function helperExternalCall(url: string) {
  await withTx(pool, async () => {
    await fetch(url); // reported
  });
}

export async function helperPoolQuery() {
  await withTx(pool, async () => {
    await pool.query("SELECT 1"); // reported
  });
}

export async function helperClean(url: string) {
  await withTx(pool, async (client) => {
    await client.query("SELECT 1");
  });
  await fetch(url);
}

export async function factoryExternalCall(url: string) {
  const tx = await beginTx(pool);
  await fetch(url); // reported
  await tx.commit();
}

export async function factoryPoolQuery() {
  const tx = await beginTx(pool);
  await pool.query("SELECT 1"); // reported
  await tx.commit();
}

export async function factoryClean(url: string) {
  const tx = await beginTx(pool);
  await tx.query("SELECT 1");
  await tx.commit();
  await fetch(url);
}
