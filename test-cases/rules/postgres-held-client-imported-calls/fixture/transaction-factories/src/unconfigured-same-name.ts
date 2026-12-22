import { beginTransaction } from "./other-db";

export async function unconfiguredImportedSameName(url: string) {
  await using query = await beginTransaction();
  await query("UPDATE orders SET state = 'done'");
  await fetch(url);
  await query.commit();
}
