import { withRolledBackTransaction } from "./testing";
import { withRolledBackTransaction as otherBarrel } from "./other";

export const configured = () =>
  withRolledBackTransaction(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users");
  });

export const twin = () =>
  otherBarrel(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  });
