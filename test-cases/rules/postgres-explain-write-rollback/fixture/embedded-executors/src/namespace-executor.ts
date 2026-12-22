import * as db from "./db";
import { withRolledBackTransaction } from "@acme/db/testing";

export async function cleanNamespaceExecutorRollback() {
  await db.query("BEGIN");
  try {
    await db.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 311");
  } finally {
    await db.query("ROLLBACK");
  }
}

export async function unsafeNamespaceExecutorCommit() {
  await db.query("BEGIN");
  try {
    await db.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 312");
  } finally {
    await db.query("COMMIT");
  }
}

export async function unsafeNamespaceExecutorHelperCommit() {
  await withRolledBackTransaction(async () => {
    await db.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 313");
    await db.query("COMMIT");
  });
}
