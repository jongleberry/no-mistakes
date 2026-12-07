import type { TransactionQuery } from "@example/db";

// Flagged once on definition: unlocked single-query helper whose name claims a lock
export async function lockHelper(query: TransactionQuery, id: string) {
  await query("SELECT id FROM parents WHERE id = $1", [id]);
}

// Accepted: takes an executed row lock
export async function lockValidHelper(query: TransactionQuery, id: string) {
  await query("SELECT id FROM parents WHERE id = $1 FOR UPDATE", [id]);
}

// Accepted: multi-query helper
export async function lockThenWriteHelper(query: TransactionQuery, id: string) {
  await query("SELECT id FROM parents WHERE id = $1 FOR UPDATE", [id]);
  await query("UPDATE parents SET active = true WHERE id = $1", [id]);
}

// Accepted: plain unlocked helper without lock name
export async function readHelper(query: TransactionQuery, id: string) {
  await query("SELECT id FROM parents WHERE id = $1", [id]);
}
