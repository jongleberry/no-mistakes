import { beginTransaction } from "@example/db";

async function lockLocally(query: (sql: string) => Promise<unknown>) {
  await query(`
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(46)
  `);
}

export async function serializableLocalHelper() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  await lockLocally(tx.query);
  await tx.commit();
}

export async function readCommittedLocalHelper() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED");
  await lockLocally(tx.query);
  await tx.commit();
}
