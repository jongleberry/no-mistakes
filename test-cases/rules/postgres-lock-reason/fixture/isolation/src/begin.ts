import { beginTransaction } from "@example/db";

export async function explicitBegin() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("BEGIN ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(1)");
  await tx.commit();
}
