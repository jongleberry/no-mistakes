import { beginTransaction } from "@example/db";
import { lockJob } from "./lock-helper";

export async function importedHelperAfterSet() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  await lockJob(tx.query);
  await tx.commit();
}
