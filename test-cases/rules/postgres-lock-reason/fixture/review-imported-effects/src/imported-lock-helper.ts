import { beginTransaction } from "@example/db";
import { lockJob } from "./lock-helper";
import { beginTransaction as outsideFactory } from "./outside-factory";

export async function lockInSerializable() {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  await lockJob(tx.query);
  await tx.commit();
}

export async function lockInReadCommitted() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await lockJob(tx.query);
  await tx.commit();
}

export async function lockThroughOutsideFactory() {
  const tx = await outsideFactory({ isolationLevel: "serializable" });
  await lockJob(tx.query);
  await tx.commit();
}

export async function importedHelperAfterSet() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  await lockJob(tx.query);
  await tx.commit();
}
