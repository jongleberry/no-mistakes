import { pool } from "./db";
import { beginTx, withTx } from "./tx-barrel";

export async function helper(url: string) {
  await withTx(pool, async () => {
    await fetch(url); // reported
    await pool.query("SELECT 1"); // reported
  });
}

export async function helperClean(url: string) {
  await withTx(pool, async (client) => {
    await client.query("SELECT 1");
  });
  await fetch(url);
}

export async function factory(url: string) {
  const tx = await beginTx(pool);
  await fetch(url); // reported
  await pool.query("SELECT 1"); // reported
  await tx.commit();
}

export async function factoryClean(url: string) {
  const tx = await beginTx(pool);
  await tx.query("SELECT 1");
  await tx.commit();
  await fetch(url);
}
