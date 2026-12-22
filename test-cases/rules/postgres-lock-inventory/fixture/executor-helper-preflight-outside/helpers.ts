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
