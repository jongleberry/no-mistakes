import type { TransactionQuery } from "@example/db";

export async function lockJob(query: TransactionQuery) {
  await query(`
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(1)
  `);
}
