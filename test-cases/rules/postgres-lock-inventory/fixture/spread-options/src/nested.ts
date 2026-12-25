import { beginTransaction } from "@example/db";
import { archiveNested, lockNested, lockNestedClient } from "../lib/items";

export async function archive(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveNested(id, { queryOptions: options });
  await archiveNested(id, { queryOptions: { query: tx } });
}

export async function lock(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockNested(id, { queryOptions: options });
}

export async function lockInline(id: string) {
  await using tx = await beginTransaction();
  await lockNested(id, { queryOptions: { query: tx, notify: false } });
}

// Only an object that runs SQL through `.query` stands for its executor.
export async function otherKey(id: string) {
  await using tx = await beginTransaction();
  const options = { client: tx };
  await lockNestedClient(id, { queryOptions: options });
}

export async function twoLevels(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const input = { queryOptions: options };
  await lockNested(id, input);
}
