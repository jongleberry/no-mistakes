import { Pool } from "pg";

const pool = new Pool();

export async function beginTx() {
  const client = await pool.connect();
  await client.query("BEGIN");
  return {
    query: (sql: string) => client.query(sql),
    commit: async () => void (await client.query("COMMIT")),
    rollback: async () => void (await client.query("ROLLBACK")),
  };
}

export async function sameFileRolledBack() {
  const tx = await beginTx();
  try {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await tx.rollback();
  }
}

export async function sameFileCommitted() {
  const tx = await beginTx();
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  await tx.commit();
}
