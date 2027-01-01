import type { SQLStatement } from "sql-template-strings";
import { query } from "@example/db";
import { filtered } from "../helpers.mts";

// A parameter that shadows the imported name is the parameter, not the
// import: its value is the caller's, never the module's fragment.
export async function shadowedImport(ACTIVE_LOCKED: SQLStatement) {
  await query(filtered({ filter: ACTIVE_LOCKED })); // GAP
}
