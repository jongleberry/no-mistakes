import { withMade } from "../lib/made";
import * as made from "../lib/made";
import type { Helper } from "../lib/make";

export const paramShadow = (withMade: Helper) =>
  withMade(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  });

export const localShadow = (fallback: Helper) => {
  const withMade = fallback;
  return withMade(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  });
};

export const namespaceShadow = (made: { withMade: Helper }) =>
  made.withMade(async (tx) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
  });
