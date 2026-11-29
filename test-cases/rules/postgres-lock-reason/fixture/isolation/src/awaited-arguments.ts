import { beginTransaction } from "@example/db";

export async function raiseIsolationInArgument() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT $1::text FROM jobs FOR UPDATE", [
    await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE"),
  ]);
  await tx.commit();
}

export async function lowerIsolationInArgument() {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT $1::text FROM jobs FOR UPDATE", [
    await tx.query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED"),
  ]);
  await tx.commit();
}
