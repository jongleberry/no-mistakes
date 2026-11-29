import { beginTransaction } from "@example/db";

export async function nested() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });

  async function acquire() {
    // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(1)");
  }

  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  await acquire();
  await tx.commit();
}
