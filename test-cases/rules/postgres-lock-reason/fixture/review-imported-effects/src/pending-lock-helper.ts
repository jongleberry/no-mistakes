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

export async function relativeSerializableCallback() {
  await beginScopedTransaction(async (tx) => {
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(44)");
  }, { isolationLevel: "serializable" });
}

export async function relativeReadCommittedCallback() {
  await beginScopedTransaction(async (tx) => {
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(45)");
  }, { isolationLevel: "read committed" });
}
