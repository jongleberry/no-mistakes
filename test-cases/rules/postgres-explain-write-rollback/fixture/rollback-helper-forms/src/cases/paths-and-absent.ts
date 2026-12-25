import { withPlain } from "../lib/plain";
import { withDir } from "../lib/dir";
import { withAbsent } from "../absent/tx";
import { withPlain as otherPlain } from "../other/plain";
import { withDir as otherDir } from "../other/dir";
import { withAbsent as otherAbsent } from "../other-absent/tx";
import { withPkgRollback } from "postgres";
import { withPkgRollback as otherPkgRollback } from "other-postgres";

export const okPlain = () => withPlain(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okDir = () => withDir(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const okAbsent = () => withAbsent(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});

export const badPlain = () => otherPlain(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badDir = () => otherDir(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const badAbsent = () => otherAbsent(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
export const okPkgRollback = () => withPkgRollback(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users");
});
export const badPkgRollback = () => otherPkgRollback(async (tx) => {
  await tx.query("EXPLAIN ANALYZE DELETE FROM users"); // reported
});
