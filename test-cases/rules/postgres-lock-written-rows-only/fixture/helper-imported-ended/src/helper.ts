import type { TransactionQuery } from "@example/db";
export async function commitTransaction(query: TransactionQuery) {
  await query(`COMMIT`);
}
