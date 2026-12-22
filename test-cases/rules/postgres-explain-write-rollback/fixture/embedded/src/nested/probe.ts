import type { PoolClient } from "@acme/db";
import { runRolledBack } from "../tx-helper";

export async function cleanNestedRelativeHelper() {
  await runRolledBack("nested", async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 60");
  });
}

export async function unsafeNestedRelativeHelperCommit() {
  await runRolledBack("nested-commit", async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 61");
    await tx.query("COMMIT");
  });
}
