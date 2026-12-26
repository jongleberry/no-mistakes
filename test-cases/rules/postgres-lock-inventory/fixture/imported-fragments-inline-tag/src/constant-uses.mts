import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { constantAfter, constantAlone, constantGiven, constantInPlace, constantInsideList, constantList, constantMember, constantNested, defaulted, importedDefaulted, importedGiven, importedInPlace, importedReturned, readByKey, readInPlace, readOptional, returned, returnedConstant } from "./constant-helpers.mts";
import { pageAlone, pageGiven, pageImported, pageInPlace, pageLocked, pageReturned } from "./constant-helpers.mts";

export async function fragments(options: { filter: SQLStatement }) {
  await query(constantInPlace(options)); // GAP
  await query(constantGiven(options)); // GAP
  await query(constantMember(options)); // GAP
  await query(constantList(options)); // GAP
  await query(constantNested(options)); // GAP
  await query(constantInsideList(options)); // GAP
  await query(importedInPlace(options)); // GAP
  await query(importedGiven(options)); // GAP
  await query(constantAfter(options)); // GAP
  await query(constantAlone()); // GAP
  await query(defaulted(options)); // GAP
  await query(returned(options)); // GAP
  await query(returnedConstant(options)); // GAP
  await query(importedDefaulted(options)); // GAP
  await query(importedReturned(options)); // GAP
  await query(readInPlace(options)); // GAP
  await query(readOptional(options)); // GAP
  await query(readByKey(options)); // GAP
}

export async function values(options: { kind: string; limit: number }) {
  await query(pageInPlace(options)); // CLEAN
  await query(pageGiven(options)); // CLEAN
  await query(pageAlone()); // CLEAN
  await query(pageLocked(options)); // LOCK
  await query(pageReturned(options)); // CLEAN
  await query(pageImported(options)); // CLEAN
}

// The same values, used where the query runs.
const ACTIVE = sql`active FOR UPDATE`;
const PAGE_SIZE = 50;
export async function here(options: { filter?: SQLStatement; limit?: number }) {
  const settings = { filter: ACTIVE, limit: PAGE_SIZE, ...options };
  await query(sql`SELECT id FROM members WHERE ${settings.filter}`); // GAP
  await query(sql`SELECT id FROM members LIMIT ${settings.limit}`); // CLEAN
}
