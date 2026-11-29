import { query } from "@example/db";
import sql from "sql-template-strings";
import { importedReasonLock } from "./imported-reason";

// deadlock-safe: account deletion conflicts with billing
await query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE");
await query(`-- deadlock-safe: prevent concurrent account removal
SELECT id FROM accounts WHERE id = $1 FOR SHARE`);

/* deadlock-safe: this marker is outside the lock's window
 * as measured from the line containing the marker.
 */
await lockAccountRow(1);

const prepared = sql``;
prepared.append(importedReasonLock);
await query(prepared);
