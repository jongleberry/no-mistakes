import { withRolledBackTransaction } from "./missing-tx";
import { withRollback } from "@fixture/missing-tx";

export const missingLocal = () =>
  withRolledBackTransaction(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  });

export const missingPackage = () =>
  withRollback(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  });
