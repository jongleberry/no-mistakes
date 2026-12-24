import { auditPool, pool } from "./db";
import { withTransaction } from "./tx";

export function loadInTransaction(ids: string[]) {
  return withTransaction(pool, async () => {
    await Promise.all(ids.map((id) => pool.query("SELECT 1 FROM orders WHERE id = $1", [id])));
  });
}

// Known gap (#8782): a call written in the `return` does not count as joined.
export function returnedFromTransaction(urls: string[]) {
  return withTransaction(pool, async () => {
    return Promise.all(urls.map((url) => fetch(url)));
  });
}

export function onTheTransactionClient(ids: string[]) {
  return withTransaction(pool, async (tx) => {
    await Promise.all(ids.map((id) => tx.query("SELECT 1 FROM orders WHERE id = $1", [id])));
  });
}

export function onAnotherPool(ids: string[]) {
  return withTransaction(pool, async () => {
    await Promise.all(ids.map((id) => auditPool.query("SELECT 1 FROM orders WHERE id = $1", [id])));
  });
}
