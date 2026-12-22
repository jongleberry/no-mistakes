import { query } from "@example/db";

// Load the current batch.
const pending =
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
export const broken;
