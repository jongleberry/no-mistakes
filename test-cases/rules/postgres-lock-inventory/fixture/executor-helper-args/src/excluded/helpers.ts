import type { QueryExecutor } from "@example/db";

export async function readOperation(
  key: string,
  membershipId: string,
  query: QueryExecutor,
) {
  const rows = await query(
    "SELECT id FROM operations WHERE key = $1 AND membership_id = $2",
    [key, membershipId],
  );
  return rows[0];
}

export async function lockOperation(key: string, query: QueryExecutor) {
  const rows = await query(
    "SELECT id FROM operations WHERE key = $1 FOR UPDATE",
    [key],
  );
  return rows[0];
}

export async function readWithOptions(
  key: string,
  { query }: { query: QueryExecutor },
) {
  const rows = await query("SELECT id FROM operations WHERE key = $1", [key]);
  return rows[0];
}

export async function lockWithOptions(
  key: string,
  opts: { tx: QueryExecutor; query?: QueryExecutor },
) {
  if (!opts.tx) return null;
  const rows = await opts.tx(
    "SELECT id FROM accounts WHERE id = $1 FOR SHARE",
    [key],
  );
  return rows[0];
}

export async function dynamicHelper(sql: string, query: QueryExecutor) {
  return query(sql);
}

export function escapingHelper(query: QueryExecutor) {
  return query;
}

export async function noopHelper(id: string, query: QueryExecutor) {
  if (query != null && typeof query === "function") {
    return id;
  }
  return null;
}

export async function recursiveLock(
  depth: number,
  key: string,
  query: QueryExecutor,
): Promise<void> {
  if (depth > 0) {
    await recursiveLock(depth - 1, key, query);
  }
  await query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [key]);
}

export default async function defaultReader(id: string, query: QueryExecutor) {
  const rows = await query("SELECT id FROM sessions WHERE id = $1", [id]);
  return rows[0];
}
