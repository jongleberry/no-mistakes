import { beginTx } from "../packages/tx";

export async function rolledBack() {
  const tx = await beginTx();
  try {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await tx.rollback();
  }
}

export async function committed() {
  const tx = await beginTx();
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  await tx.commit();
}
