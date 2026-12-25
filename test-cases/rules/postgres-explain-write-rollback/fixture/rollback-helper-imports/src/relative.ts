import { withRolledBackTransaction } from "./testing/tx";
import { withRolledBackTransaction as otherRelative } from "./other/tx";

export const configured = () =>
  withRolledBackTransaction(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users");
  });

export const twin = () =>
  otherRelative(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  });
