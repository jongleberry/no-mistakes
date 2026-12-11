import { registry } from "./registry.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[]) {
  await runBatch(rows, registry.direct);
  await runBatch(rows, await registry.direct);
  await runBatch(rows, await registry.mixed);
  await runBatch(rows, await registry.promised);
  await runBatch(rows, await registry.unconfiguredPromise);
  await runBatch(rows, await registry.conditionOnly);
  await runBatch(rows, await registry.clean);
}
