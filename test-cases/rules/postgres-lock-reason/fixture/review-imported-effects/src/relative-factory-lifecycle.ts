import { beginTransaction } from "./db/factory";

export async function lockAfterEarlyExit(stop: boolean) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  if (stop) {
    await tx.commit();
    return;
  }

  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT id FROM jobs FOR UPDATE");
  await tx.commit();
}
