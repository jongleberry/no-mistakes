import { withRollback } from "../packages/tx";
import { withRollback as otherPkg } from "../packages/other-tx";

export const configured = () =>
  withRollback(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users");
  });

export const twin = () =>
  otherPkg(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  });
