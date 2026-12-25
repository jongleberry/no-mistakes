// Imports the package by name, which is how the entry learns its source file.
import { beginTx, withTx } from "@fixture/tx";
import { pool } from "./db";

export async function helper(url: string) {
  await withTx(pool, async () => {
    await fetch(url); // reported
  });
}

export async function factory(url: string) {
  const tx = await beginTx(pool);
  await fetch(url); // reported
  await tx.commit();
}
