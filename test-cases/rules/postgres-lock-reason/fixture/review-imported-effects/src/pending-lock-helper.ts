import { beginTransaction as beginScopedTransaction } from "./db/factory";
import { lockJob } from "./lock-helper";

export async function lockInSerializableThroughBarrel() {
  const tx = await beginScopedTransaction({ isolationLevel: "serializable" });
  await lockJob(tx.query);
  await tx.commit();
}

export async function lockInReadCommittedThroughBarrel() {
  const tx = await beginScopedTransaction({ isolationLevel: "read committed" });
  await lockJob(tx.query);
  await tx.commit();
}
