// Imports the package by name, which is how the entry learns its source file.
import { beginTx } from "@fixture/tx";

export async function rolledBack() {
  const tx = await beginTx();
  try {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await tx.rollback();
  }
}
