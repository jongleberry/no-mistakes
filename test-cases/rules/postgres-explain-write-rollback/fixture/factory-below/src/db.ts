import { Pool } from "pg";

const pool = new Pool();

export async function rolledBack() {
  const tx = await beginTransaction();
  try {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // rolled back
  } finally {
    await tx.rollback();
  }
}

export async function committed() {
  const tx = await beginTransaction();
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // committed
  await tx.commit();
}

export const beginTransaction = async () => {
  const client = await pool.connect();
  await client.query("BEGIN");
  return {
    query: (sql: string) => client.query(sql),
    commit: async () => void (await client.query("COMMIT")),
    rollback: async () => void (await client.query("ROLLBACK")),
  };
};
