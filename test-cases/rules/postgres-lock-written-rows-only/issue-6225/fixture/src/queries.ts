import { beginTransaction, query } from "@example/db";

// Pre-lock on inheritance parent with ONLY: proves parent PK -> redundant-prelock advisory.
export async function prelockParentOnly(id: string) {
  await using tx = await beginTransaction();
  await tx("SELECT 1 FROM ONLY accounts WHERE id = $1 FOR UPDATE", [id]);
  await tx(
    "UPDATE accounts SET status = 'done' WHERE id = $1 AND status = 'open'",
    [id],
  );
}

// Pre-lock on inheritance parent without ONLY: cannot prove single-row scope -> unanalyzable advisory.
export async function prelockParentDefault(id: string) {
  await using tx = await beginTransaction();
  await tx("SELECT 1 FROM accounts WHERE id = $1 FOR UPDATE", [id]);
  await tx(
    "UPDATE accounts SET status = 'done' WHERE id = $1 AND status = 'open'",
    [id],
  );
}

// Subquery lock on inheritance parent with ONLY: proves parent PK -> redundant-subquery-lock advisory.
export function deleteParentOnly() {
  return query(
    "DELETE FROM ONLY accounts WHERE id IN (SELECT id FROM ONLY accounts WHERE status = 'open' FOR UPDATE)",
  );
}

// Subquery lock on inheritance parent without ONLY: fails key/scope proof -> guard-exists-lock advisory.
export function deleteParentDefault() {
  return query(
    "DELETE FROM accounts WHERE id IN (SELECT id FROM accounts WHERE status = 'open' FOR UPDATE)",
  );
}
