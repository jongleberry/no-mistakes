import { withCast, withDefaultMade, withMade } from "../barrels";
import { withMade as withStarMade } from "../barrels/star";
import { withExternalStar } from "../barrels/star-external";
import { withMade as withAliasMade } from "@/lib/made";
import { withExternalStar as withDirectStar } from "../lib/star-external";
import {
  withCast as otherCast,
  withDefaultMade as otherDefaultMade,
  withMade as otherBarrelMade,
} from "../other/barrel";
import { withMade as otherStarMade } from "../other/star";
import { withExternalStar as otherExternalStar } from "../other/star-external-barrel";
import { withDbTx as withDirectDbTx } from "../db/tx";
import { withDbTx as withBarrelDbTx } from "../db";
import { withDbTx as otherDbTx } from "../other/db-tx";
import { withMade as otherAliasMade } from "@/other/made";
import { withExternalStar as otherDirectStar } from "../other/star-external";

export const okBarrelMade = () => withMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okBarrelCast = () => withCast(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okBarrelDefault = () => withDefaultMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okStarMade = () => withStarMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okStarExternal = () => withExternalStar(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okAliasMade = () => withAliasMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okDirectStar = () => withDirectStar(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});

export const badBarrelMade = () => otherBarrelMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badBarrelCast = () => otherCast(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badBarrelDefault = () => otherDefaultMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badStarMade = () => otherStarMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badStarExternal = () => otherExternalStar(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badAliasMade = () => otherAliasMade(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badDirectStar = () => otherDirectStar(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const okDirectDbTx = () => withDirectDbTx(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okBarrelDbTx = () => withBarrelDbTx(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const badDbTx = () => otherDbTx(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
