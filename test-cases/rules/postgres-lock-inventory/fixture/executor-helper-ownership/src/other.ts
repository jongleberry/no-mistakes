export { adapter } from "@example/store";
import type { TransactionQuery } from "@example/db";
export function otherHelper(query: TransactionQuery, id: string) {
  return query("SELECT id FROM jobs WHERE id = $1", [id]);
}
export function reopenRequests(query, id: string) {
  return query("UPDATE requests SET open = true WHERE id = $1", [id]);
}
