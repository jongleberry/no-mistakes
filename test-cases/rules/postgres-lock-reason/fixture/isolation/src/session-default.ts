import { beginTransaction } from "@example/db";

export async function startWithSessionDefault() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(
    "SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE; BEGIN; COMMIT AND CHAIN",
  );
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(1)");

  await tx.query("SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE; COMMIT; BEGIN");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(2)");
  await tx.commit();
}
