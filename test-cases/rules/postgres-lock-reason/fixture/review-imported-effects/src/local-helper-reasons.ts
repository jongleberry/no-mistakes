import { beginTransaction, type TransactionQuery } from "@example/db";

async function lockWithDefinitionReason(query: TransactionQuery) {
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await query("SELECT id FROM jobs FOR UPDATE");
}

async function lockWithoutReason(query: TransactionQuery) {
  await query("SELECT id FROM jobs FOR UPDATE");
}

async function setSerializable(query: TransactionQuery) {
  await query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
}

export async function useDefinitionReason() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await lockWithDefinitionReason(tx.query);
  await lockWithoutReason(tx.query);
  await tx.commit();
}

export async function useAwaitedHelperInTry() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  try {
    await setSerializable(tx.query);
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT id FROM jobs FOR UPDATE");
  } catch {
    await tx.rollback();
    return;
  }
  await tx.commit();
}
