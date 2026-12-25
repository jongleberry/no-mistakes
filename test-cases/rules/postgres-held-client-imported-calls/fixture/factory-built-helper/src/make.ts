import type { Pool } from "pg";

export function makeTransactionHelper() {
  return async (pool: Pool, fn: () => Promise<void>) => {
    const client = await pool.connect();
    try {
      await fn();
    } finally {
      client.release();
    }
  };
}

export function makeTransactionHelpers() {
  return { withDestructuredTx: makeTransactionHelper() };
}
