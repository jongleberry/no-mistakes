import { query } from "@example/db";
import sql from "sql-template-strings";
import { importedReasonLock, importedUnmarkedLock } from "./imported-reason";

// deadlock-safe: account deletion conflicts with billing
await query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE");
await query(`-- deadlock-safe: prevent concurrent account removal
/* café */ SELECT id FROM accounts WHERE id = $1 FOR SHARE`);

/* deadlock-safe: this marker is outside the lock's window
 * as measured from the line containing the marker.
 */
await lockAccountRow(1);

const prepared = sql``;
prepared.append(importedReasonLock);
await query(prepared);

const documented = sql``;
documented.append(importedUnmarkedLock);
documented.append(" -- deadlock-safe: maintain the account update lock through billing");
await query(documented);

// no-mistakes-disable-next-line postgres-lock-inventory
await query("SELECT id FROM accounts WHERE id = $11 FOR UPDATE");
