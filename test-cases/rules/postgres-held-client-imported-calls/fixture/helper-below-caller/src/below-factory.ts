import { pool } from "./db";

export async function fetchBeforeCommit(url: string) {
  const tx = await beginBelow();
  await fetch(url); // held by the factory below
  await tx.commit();
}

export async function fetchAfterCommit(url: string) {
  const tx = await beginBelow();
  await tx.commit();
  await fetch(url);
}

export const beginBelow = async () => {
  const client = await pool.connect();
  await client.query("BEGIN");
  return {
    commit: async () => {
      await client.query("COMMIT");
      client.release();
    },
  };
};
