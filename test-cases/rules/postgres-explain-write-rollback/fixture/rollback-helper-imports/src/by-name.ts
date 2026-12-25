// Imports the package by name, which is how the entry learns its source file.
import { withRollback } from "@fixture/tx";

export const plan = () =>
  withRollback(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users");
  });
