import { beginTransaction } from "@example/db";
import { setSerializable } from "./set-isolation-helper";

export async function lockAfterAwaitedHelper() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await setSerializable(tx.query);
  await tx.query(`
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(55)
  `);
  await tx.commit();
}

export async function lockAfterUnawaitedHelper() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  void setSerializable(tx.query);
  await tx.query(`
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(56)
  `);
  await tx.commit();
}
