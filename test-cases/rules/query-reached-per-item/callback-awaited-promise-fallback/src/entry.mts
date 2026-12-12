import { registry } from "./native.mjs";
import { registry as custom } from "./shadowed.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[]) {
  await runBatch(rows, await registry.cb);
  await runBatch(rows, await custom.cb);
}
