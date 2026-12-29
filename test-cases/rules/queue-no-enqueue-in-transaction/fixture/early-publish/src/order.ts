import { openBatch, inspectBatch } from "@kiln/store";
import { announce } from "@kiln/feed";

export async function fireClay() {
  await using batch = await openBatch();
  await announce();
  inspectBatch(batch);
}
