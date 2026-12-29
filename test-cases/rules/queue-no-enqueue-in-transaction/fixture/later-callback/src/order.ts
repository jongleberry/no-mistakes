import { beginTransaction, inspectBatch } from "@kiln/store";
import { announce } from "@kiln/feed";

export async function fireClay(ids: number[]) {
  await using batch = await beginTransaction();
  await announce();
  await Promise.all(ids.map(id => inspectBatch(batch, id)));
}
