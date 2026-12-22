import db from "./db";
import { withRolledBackTransaction } from "@acme/db/testing";

export async function cleanDefaultExecutorRollback() {
  await db.query("BEGIN");
  try {
    await db.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 301");
  } finally {
    await db.query("ROLLBACK");
  }
}

export async function unsafeDefaultExecutorCommit() {
  await db.query("BEGIN");
  try {
    await db.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 302");
  } finally {
    await db.query("COMMIT");
  }
}

export async function unsafeDefaultExecutorHelperCommit() {
  await withRolledBackTransaction(async () => {
    await db.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 303");
    await db.query("COMMIT");
  });
}
