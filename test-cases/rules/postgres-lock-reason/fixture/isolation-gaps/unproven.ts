import { beginTransaction, query } from "@example/db";

export async function lockJob(replacement: (sql: string) => Promise<unknown>) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(
    `-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
     SELECT pg_advisory_xact_lock($1)`,
    [
      ((tx.query = replacement),
      await query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE", { transaction: tx }),
      1),
    ],
  );
}

export async function lockJobWithoutSetting(replacement: (sql: string) => Promise<unknown>) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(
    `-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
     SELECT pg_advisory_xact_lock($1)`,
    [((tx.query = replacement), await query("SELECT 1", { transaction: tx }), 1)],
  );
}
