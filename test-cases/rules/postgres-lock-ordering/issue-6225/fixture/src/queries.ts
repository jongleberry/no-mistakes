import { query } from "@example/db";

// Non-ONLY on inheritance parent: PK does not prove single-row across children -> report missing ORDER BY.
export function lockParentDefault(id: string, statuses: string[]) {
  return query(
    "SELECT id FROM accounts WHERE id = $1 AND status = ANY($2) FOR UPDATE",
    [id, statuses],
  );
}

// ONLY on inheritance parent: PK proves single-row within parent -> pass.
export function lockParentOnly(id: string, statuses: string[]) {
  return query(
    "SELECT id FROM ONLY accounts WHERE id = $1 AND status = ANY($2) FOR UPDATE",
    [id, statuses],
  );
}

// Controls: leaf child, partitioned parent, and ordinary table still prove single-row -> pass.
export function lockLeafChild(id: string, statuses: string[]) {
  return query(
    "SELECT id FROM legacy_accounts WHERE id = $1 AND status = ANY($2) FOR UPDATE",
    [id, statuses],
  );
}

export function lockPartitioned(id: string, statuses: string[]) {
  return query(
    "SELECT id FROM events WHERE id = $1 AND status = ANY($2) FOR UPDATE",
    [id, statuses],
  );
}

export function lockOrdinary(id: string, statuses: string[]) {
  return query(
    "SELECT id FROM profiles WHERE id = $1 AND status = ANY($2) FOR UPDATE",
    [id, statuses],
  );
}
