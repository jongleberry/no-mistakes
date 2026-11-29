import { query } from "@example/db";

// deadlock-safe: account deletion conflicts with billing
await query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE");
await query(`-- deadlock-safe: prevent concurrent account removal
SELECT id FROM accounts WHERE id = $1 FOR SHARE`);

await lockAccountRow(1);
