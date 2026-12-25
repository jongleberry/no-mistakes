import {
  beginTransaction,
  transaction,
  registerAfterCommit,
  type QueryExecutor,
} from "@example/db";
import { forward } from "@example/cache";
import {
  readOperation,
  lockOperation,
  readWithOptions,
  lockWithOptions,
  forwardRead,
  forwardLockOptions,
  defaultReader,
} from "./excluded/barrel";
import * as rawHelpers from "./excluded/helpers";

async function localReader(id: string, query: QueryExecutor) {
  const rows = await query("SELECT id FROM items WHERE id = $1", [id]);
  return rows[0];
}

async function localAdvisory(query: QueryExecutor, lockKey: number) {
  try {
    return await query("SELECT 1");
  } finally {
    await query("SELECT pg_advisory_xact_lock($1)", [lockKey]);
  }
}

export async function cleanCalls(key: string, membershipId: string) {
  await using query = await beginTransaction();
  await query("UPDATE operations SET status = 'running' WHERE key = $1", [key]);
  await readOperation(key, membershipId, query);
  await localReader(key, query);
  await readWithOptions(key, { query });
  await forwardRead(key, membershipId, query);
  await defaultReader(key, query);
  await rawHelpers.noopHelper(key, query);
  registerAfterCommit(query, () => {});
  return rawHelpers.readOperation(key, membershipId, query);
}

export async function lockCalls(key: string, lockKey: number) {
  await using query = await beginTransaction();
  await lockOperation(key, query);
  await localAdvisory(query, lockKey);
  await lockWithOptions(key, { tx: query });
  await forwardLockOptions(key, { tx: query });
  await rawHelpers.recursiveLock(2, key, query);
  await transaction(async (tx) => {
    async function nestedLock(exec: QueryExecutor) {
      const rows = await exec(
        "SELECT id FROM orders WHERE id = $1 FOR NO KEY UPDATE",
        [key],
      );
      return rows[0];
    }
    await nestedLock(tx.query);
  });
}

export async function unresolvedCalls(
  key: string,
  sql: string,
  cb: (q: QueryExecutor) => Promise<void>,
  extra: unknown[],
) {
  await using query = await beginTransaction();
  await forward(query, sql);
  await rawHelpers.dynamicHelper(sql, query);
  rawHelpers.escapingHelper(query);
  await cb(query);
  await readOperation(...(extra as [string, string]), query);
  await readOperation?.(key, "m", query);
}
