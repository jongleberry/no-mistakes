import { beginTransaction } from "@example/db";

export async function chained() {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  await tx.query(`
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
    COMMIT AND CHAIN;
    -- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
    SELECT pg_advisory_xact_lock(1);
  `);
  // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(2)");
  await tx.commit();
}
