import { getClient } from "@acme/db";

const JOB_IDS = [50, 51] as const;

export async function cleanForOfRollback() {
  const client = await getClient();
  for (const id of JOB_IDS) {
    await client.query("BEGIN");
    try {
      await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
    } finally {
      await client.query("ROLLBACK");
    }
  }
}

export async function unsafeExplainInsideOuterLoopTx() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    for (const id of JOB_IDS) {
      await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
    }
  } finally {
    await client.query("ROLLBACK");
  }
}
