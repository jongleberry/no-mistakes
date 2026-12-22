import { query } from "@example/db";

/* deadlock-safe: caller orders batch keys */
const pending =
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
export const broken;
