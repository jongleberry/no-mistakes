import { registry } from "./early-sibling-registry.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[]) {
  await runBatch(rows, await registry.cb);
}
