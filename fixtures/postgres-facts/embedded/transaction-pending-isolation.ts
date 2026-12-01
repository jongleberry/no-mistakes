import { beginTransaction } from "@example/db";
import { beginTransaction as beginRelativeTransaction } from "./transaction";

export async function lockOnProvenTransaction() {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  const executor = await beginRelativeTransaction();
  // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
  await executor("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [1], { transaction: tx });
  await tx.commit();
}
