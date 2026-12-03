import { beginTransaction } from "@example/db";
import { commitTransaction } from "./helper";
export async function writeAfterImportedCommit(userId: string) {
  const tx = await beginTransaction();
  await tx.query(`SELECT 1 FROM users WHERE id = $1 FOR UPDATE`, [userId]);
  await commitTransaction(tx.query);
  await tx.query(`UPDATE users SET value = 1 WHERE id = $1`, [userId]);
}
