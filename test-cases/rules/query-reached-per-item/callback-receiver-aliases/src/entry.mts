import { write } from "@fixture/store";
import { exportedRegistry } from "./registry.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

const clean = async (_id: string) => {};
declare function make(): { cb: Callback; nested: { cb: Callback } };
declare function load(): Promise<{ cb: Callback }>;

export async function run(rows: string[]) {
  const registry = make();
  await runBatch(rows, registry.cb);

  const loaded = await load();
  await runBatch(rows, loaded.cb);

  const first = make();
  const second = first;
  await runBatch(rows, second.cb);

  const deep = make();
  await runBatch(rows, deep.nested.cb);

  const localDirty = { cb: (id: string) => write(id) };
  await runBatch(rows, localDirty.cb);

  const localClean = { cb: clean };
  await runBatch(rows, localClean.cb);

  const importedAlias = exportedRegistry;
  await runBatch(rows, importedAlias.dirty);

  const importedSafeAlias = exportedRegistry;
  await runBatch(rows, importedSafeAlias.clean);

  let reassigned = make();
  reassigned = { cb: clean, nested: { cb: clean } };
  await runBatch(rows, reassigned.cb);

  const reflectMutated = { cb: (id: string) => write(id) };
  Reflect.set(reflectMutated, "cb", clean);
  await runBatch(rows, reflectMutated.cb);
}
