import sql from "sql-template-strings";
import { query } from "@example/db";
import { addSuffix, constantForwarded, constantInPlace, defaultCompared, defaultDestructured, defaultFallback, defaultForwarded, defaultMember, defaultNested, defaultOrder, defaultPassed, defaultReturned, defaultTested, forwardedAfterLog, importedForwarded, loggedAfter, loggedDefault, loggedFallback, loggedNested, loggedPicked, loggedSettings, relayedDefault } from "./default-helpers.mts";
import type { Options } from "./skipped-helpers.mts";

// A bound SQL default that the caller may replace does not hide the query.
export async function bound(id: string, options: Options) {
  await query(defaultOrder(options)); // LOCK
  await query(defaultTested(options)); // LOCK
  await query(defaultCompared(options)); // LOCK
  await query(defaultForwarded(options)); // LOCK
  await query(defaultPassed(options)); // LOCK
  await query(defaultFallback(options, id)); // LOCK
  await query(defaultReturned(options)); // LOCK
  await query(defaultNested(options)); // LOCK
  await query(defaultDestructured(options)); // LOCK
  await query(defaultMember(options)); // LOCK
  await query(loggedAfter(options)); // LOCK
  await query(loggedSettings(options)); // LOCK
  await query(forwardedAfterLog(options)); // LOCK
  await query(constantInPlace(options)); // LOCK
  await query(constantForwarded(options)); // LOCK
  await query(importedForwarded(options)); // LOCK
  const statement = sql`SELECT id FROM t`;
  addSuffix(statement, options);
  await query(statement); // LOCK
}

// One that is part of the text does, once a skipped call was given it.
export async function appended(id: string, options: Options) {
  await query(loggedDefault(options)); // GAP
  await query(loggedFallback(options, id)); // GAP
  await query(loggedNested(options)); // GAP
  await query(relayedDefault(options)); // GAP
  await query(loggedPicked(options)); // GAP
}
