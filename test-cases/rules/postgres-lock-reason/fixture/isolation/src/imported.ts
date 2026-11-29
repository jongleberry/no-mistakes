import { beginTransaction } from "@example/db";
import { importedLock } from "./statement.ts";

export async function lockImportedStatement() {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
  await tx.query(`${importedLock}`, [1]);
  await tx.commit();
}
