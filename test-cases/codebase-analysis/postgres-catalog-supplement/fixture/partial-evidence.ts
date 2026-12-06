import { query } from "@example/db";

export async function preserveLocalFindings() {
  await query("LOCK TABLE accounts IN EXCLUSIVE MODE");
  await query("SELECT id FROM accounts WHERE id NOT IN (SELECT id FROM account_archive)");
}
