// no-mistakes-disable-file postgres-lock-inventory
import { query } from "@example/db";

await query("SELECT id FROM accounts WHERE id = $10 FOR UPDATE");
