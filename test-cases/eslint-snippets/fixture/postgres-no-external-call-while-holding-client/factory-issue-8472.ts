import { beginTransaction } from "./db";

export async function complete(id: string) {
  await using query = await beginTransaction();
  await query("UPDATE orders SET state = 'done' WHERE id = $1", [id]);
  await fetch("https://example.invalid/purge");
  await query.commit();
}
