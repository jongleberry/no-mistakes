import * as db from "./db";
import { beginTransaction as startTx } from "./db";

async function notifyWithTx(query: (sql: string) => Promise<unknown>, url: string) {
  await query("UPDATE orders SET notified = true");
  await fetch(url);
}

export async function aliasedAndNamespace(url: string) {
  await using tx1 = await startTx();
  await fetch(url);
  await tx1.commit();

  await using tx2 = await db.beginTransaction();
  await notifyWithTx(tx2, url);
  await tx2.commit();
}
