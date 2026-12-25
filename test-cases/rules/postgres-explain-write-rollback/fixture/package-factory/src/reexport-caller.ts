import { beginTx } from "./tx-barrel";

export async function rolledBack() {
  const tx = await beginTx();
  try {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await tx.rollback();
  }
}
