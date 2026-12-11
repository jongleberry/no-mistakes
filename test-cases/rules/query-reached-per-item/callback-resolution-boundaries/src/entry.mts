import { write } from "@fixture/store";
import { registry } from "./registry.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

const clean = async () => {};
const plain = (id: string) => write(id);
const patched = (id: string) => write(id);
Object.assign(patched, { then(resolve: (callback: Callback) => void) { resolve(clean); } });
declare function make(): { cb: Callback };
declare function load(): Promise<{ cb: Callback }>;

export async function run(rows: string[], flag: boolean) {
  await runBatch(rows, make().cb);
  await runBatch(rows, (await load()).cb);
  await runBatch(rows, flag ? clean : make().cb);
  await runBatch(rows, registry["nested.safe"] ?? clean);
  await runBatch(rows, registry.nested.safe ?? clean);
  await runBatch(rows, (0 && write) || clean);
  await runBatch(rows, 0 || write);
  await runBatch(rows, 1 && write);
  await runBatch(rows, await plain);
  await runBatch(rows, await patched);
}
