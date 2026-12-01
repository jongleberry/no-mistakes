import { beginTransaction, type TransactionQuery } from "@example/db";

async function setSerializable(query: TransactionQuery) {
  await query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
}

async function restartSerializable(query: TransactionQuery) {
  await query("COMMIT; BEGIN ISOLATION LEVEL SERIALIZABLE");
}

export async function setViaHelper() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await setSerializable(tx.query);
  await tx.query(`
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(51)
  `);
  await tx.commit();
}

export async function restartInLoop(again: boolean) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  while (again) {
    await tx.query(`
      -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
      SELECT pg_advisory_xact_lock(52)
    `);
    await restartSerializable(tx.query);
  }
  await tx.commit();
}
