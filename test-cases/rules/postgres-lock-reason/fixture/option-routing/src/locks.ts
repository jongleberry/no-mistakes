import { beginTransaction } from "./db/factory";

export async function fromBarrel(selectExecutor: () => unknown) {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(1)");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(2)", { executor: selectExecutor() });
}
