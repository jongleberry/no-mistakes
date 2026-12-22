import { beginTransaction } from "@example/db";
import { adapter } from "@example/store";
import { addRow, load, lookup, reserve, addBatch, reserveDirect, unproven } from "./helpers";

export async function run(id: string, fragment: string) {
  await using query = await beginTransaction();
  await addRow(id, { query });
  await load(id, { query });
  await lookup(id, { query });
  await reserve(id, { query });
  await addBatch(fragment, { query });
  await adapter.applyEffects(query, id);
}

export async function defer(id: string) {
  await using transaction = await beginTransaction();
  return async () => {
    await addRow(id, { query: transaction });
    await load(id, { query: transaction });
    await lookup(id, { query: transaction });
  };
}

export async function audit(id: string, fallback: Function) {
  await using query = await beginTransaction();
  await reserveDirect(id, { query });
  await reserveDirect(id, { query });
  await unproven({ query }, fallback);
  await addBatch(id, { query });
}
