import { query } from "@example/db";

// Non-ONLY on inheritance parent: PK does not prove single-row source -> report missing ORDER BY.
export function upsertFromParentDefault(id: string) {
  return query(
    "INSERT INTO profiles (id) SELECT id FROM accounts WHERE id = $1 ON CONFLICT (id) DO NOTHING",
    [id],
  );
}

// ONLY on inheritance parent: PK proves single-row source -> pass.
export function upsertFromParentOnly(id: string) {
  return query(
    "INSERT INTO profiles (id) SELECT id FROM ONLY accounts WHERE id = $1 ON CONFLICT (id) DO NOTHING",
    [id],
  );
}

// Controls: leaf child and partitioned parent still prove single-row source -> pass.
export function upsertFromLeafChild(id: string) {
  return query(
    "INSERT INTO profiles (id) SELECT id FROM legacy_accounts WHERE id = $1 ON CONFLICT (id) DO NOTHING",
    [id],
  );
}

export function upsertFromPartitioned(id: string) {
  return query(
    "INSERT INTO profiles (id) SELECT id FROM events WHERE id = $1 ON CONFLICT (id) DO NOTHING",
    [id],
  );
}
