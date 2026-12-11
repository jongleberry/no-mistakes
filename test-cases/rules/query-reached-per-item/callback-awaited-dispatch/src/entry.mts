import { write } from "@fixture/store";
import { registry } from "./registry.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

const clean = async () => {};

export async function run(rows: string[], optional?: Promise<Callback>) {
  await runBatch(rows, (await clean) ?? write);
  await runBatch(rows, (await clean) || write);
  await runBatch(rows, await (optional ?? (async () => {})));
  await runBatch(rows, await (optional || (async () => {})));
  await runBatch(rows, (await (optional && clean)) ?? clean);
  await runBatch(rows, await (optional ?? ((id) => write(id))));
  await runBatch(rows, await registry.cb);
}
