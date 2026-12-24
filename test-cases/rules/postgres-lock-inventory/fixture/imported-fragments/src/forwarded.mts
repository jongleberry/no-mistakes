import sql, { type SQLStatement } from "sql-template-strings";
import { query } from "@example/db";
import * as fragments from "./fragments.mts";
import { defaulted, extends_, namedType, positional, returnsIt } from "./fragments.mts";
import { missing } from "./missing.mts";

declare function made(): SQLStatement;

// The unknown values of `unknown.mts`, through a helper that only forwards them.
function forward({ ownerId, subjectId }: fragments.GrantArgs) {
  return namedType({ ownerId, subjectId });
}
function forwardWhole(args: fragments.GrantArgs) {
  return namedType(args);
}
function forwardPositional({ ownerId, subjectId }: fragments.GrantArgs) {
  return positional(ownerId, subjectId);
}
function forwardDefaulted({ ownerId, tail }: { ownerId: string; tail?: SQLStatement }) {
  return defaulted({ ownerId, tail });
}
function forwardExtends({ tail }: { tail: SQLStatement }) {
  return extends_({ tail });
}
function forwardReturns({ tail }: { tail: SQLStatement }) {
  return returnsIt({ tail });
}
function forwardMissing({ ownerId, subjectId }: fragments.GrantArgs) {
  return missing({ ownerId, subjectId });
}

export async function forwardedUnknown(ownerId: string, options: fragments.GrantArgs, given: SQLStatement) {
  await query(forward(options)); // GAP
  await query(forwardWhole(options)); // GAP
  await query(forward({ ownerId, subjectId: given })); // GAP
  await query(forward({ ownerId, subjectId: made() })); // GAP
  await query(forward({ ownerId, subjectId: sql`a`.append(given) })); // GAP
  await query(forward({ ...options, subjectId: sql`a` })); // GAP
  await query(forwardWhole({ ownerId, subjectId: given })); // GAP
  await query(forwardPositional({ ownerId, subjectId: given })); // GAP
  await query(forwardDefaulted({ ownerId, tail: given })); // GAP
  await query(forwardExtends({ tail: sql`SELECT 1` })); // GAP
  await query(forwardReturns({ tail: sql`SELECT 1` })); // GAP
  await query(forwardMissing({ ownerId, subjectId: sql`a` })); // GAP
}

export async function forwardedKnown(ownerId: string) {
  await query(forward({ ownerId, subjectId: sql`a FOR UPDATE` })); // LOCK
  await query(forward({ ownerId, subjectId: sql`a` })); // CLEAN
  await query(forwardWhole({ ownerId, subjectId: sql`a FOR UPDATE` })); // LOCK
  await query(forwardWhole({ ownerId, subjectId: sql`a` })); // CLEAN
  await query(forwardPositional({ ownerId, subjectId: sql`a FOR UPDATE` })); // LOCK
  await query(forwardPositional({ ownerId, subjectId: sql`a` })); // CLEAN
  await query(forwardDefaulted({ ownerId })); // LOCK
  await query(forwardDefaulted({ ownerId, tail: sql` LIMIT 1` })); // CLEAN
}

// A boolean result must not read as `undefined`, however it is reached.
function isLocked(status: string) {
  const locked = "locked";
  return status === locked;
}
function forwardsStatus({ status }: { status: string }) {
  const statement = sql`SELECT id FROM t`;
  if (isLocked(status)) statement.append(sql` FOR UPDATE`);
  return statement;
}
function forwardsTwice({ status }: { status: string }) {
  return forwardsStatus({ status });
}
function besideFragment(status: string) {
  const statement = sql`SELECT id FROM t WHERE EXISTS (`.append(positional(status, sql`a`)).append(sql`)`);
  if (isLocked(status)) statement.append(sql` FOR UPDATE`);
  return statement;
}
function lockClause({ status }: { status: string }) {
  if (isLocked(status)) return "FOR UPDATE";
  return "LIMIT 1";
}
function chosenClause({ locked }: { locked: boolean }) {
  if (locked) return "FOR UPDATE"; // LOCK
  return "LIMIT 1";
}
export async function booleans(status: string) {
  await query(forwardsStatus({ status })); // GAP
  await query(forwardsTwice({ status })); // GAP
  await query(besideFragment(status)); // GAP
  await query(`SELECT id FROM t ${lockClause({ status })}`); // GAP
  await query(`SELECT id FROM t ${chosenClause({ locked: true })}`);
  await query(`SELECT id FROM t ${chosenClause({ locked: false })}`); // CLEAN
}

// A `const` is read in an object or array, or when a helper makes the call. On
// its own at the executor's call it is a builder that the helper may append to.
export async function constant(ownerId: string) {
  const subjectId = sql`a`;
  await query(positional(ownerId, subjectId)); // GAP
}
