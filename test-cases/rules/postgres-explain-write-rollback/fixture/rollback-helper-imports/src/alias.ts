import { withRolledBackTransaction } from "@/testing/tx";
import { withRolledBackTransaction as otherAlias } from "@/other/tx";

export const configured = () =>
  withRolledBackTransaction(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users");
  });

export const twin = () =>
  otherAlias(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  });
