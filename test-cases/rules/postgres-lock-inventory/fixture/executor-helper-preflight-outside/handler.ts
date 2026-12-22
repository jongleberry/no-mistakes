import { beginTransaction, query as dbQuery } from "@example/db";
import { readOperation } from "./helpers";

export async function handle(key: string, membershipId: string) {
  const preflight = await readOperation(key, membershipId, dbQuery);
  if (!preflight) return null;
  await using query = await beginTransaction();
  await query("SELECT id FROM jobs WHERE key = $1 FOR UPDATE", [key]);
  await readOperation(key, membershipId, query);
  return dbQuery;
}
