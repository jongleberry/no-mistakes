import withDefaultMade, { default as withDefaultNamed } from "../lib/default-made";
import * as defaultNs from "../lib/default-made";
import * as madeNs from "../lib/made";
import otherDefaultMade, { default as otherDefaultNamed } from "../other/default-made";
import * as otherDefaultNs from "../other/default-made";
import * as otherMadeNs from "../other/made";

export const okDefault = () => withDefaultMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okDefaultNamed = () => withDefaultNamed(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okDefaultNs = () => defaultNs.default(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okMadeNs = () => madeNs.withMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});

export const badDefault = () => otherDefaultMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badDefaultNamed = () => otherDefaultNamed(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badDefaultNs = () => otherDefaultNs.default(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badMadeNs = () => otherMadeNs.withMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
