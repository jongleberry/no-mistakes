import {
  withBound,
  withCast,
  withCond,
  withDeclared,
  withDestructured,
  withMade,
  withMember,
  withSatisfies,
  withTraced,
} from "../lib/made";
import {
  withBound as otherBound,
  withCast as otherCast,
  withCond as otherCond,
  withDeclared as otherDeclared,
  withDestructured as otherDestructured,
  withMade as otherMade,
  withMember as otherMember,
  withSatisfies as otherSatisfies,
  withTraced as otherTraced,
} from "../other/made";

export const okMade = () => withMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okDestructured = () => withDestructured(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okTraced = () => withTraced(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okCast = () => withCast(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okSatisfies = () => withSatisfies(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okMember = () => withMember(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okBound = () => withBound(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okCond = () => withCond(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okDeclared = () => withDeclared(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});

export const badMade = () => otherMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badDestructured = () => otherDestructured(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badTraced = () => otherTraced(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badCast = () => otherCast(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badSatisfies = () => otherSatisfies(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badMember = () => otherMember(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badBound = () => otherBound(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badCond = () => otherCond(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badDeclared = () => otherDeclared(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
