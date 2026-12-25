import { beginTransaction, query as dbQuery } from "@example/db";
import { readOperation } from "./helpers";

export async function handle(key: string, membershipId: string) {
  await using query = await beginTransaction();
  const preflight = await readOperation(key, membershipId, query);
  if (!preflight) return null;
  await query("SELECT id FROM jobs WHERE key = $1 FOR UPDATE", [key]);
  await readOperation(key, membershipId, query);
  return dbQuery;
}
