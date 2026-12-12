import { write } from "@fixture/store";
import { restored } from "./barrel.mjs";
import * as factory from "./factory.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

const registry: Record<string, Callback | undefined> = { clean: async () => {} };

export async function run(rows: string[], key: string) {
  factory.reset();
  await runBatch(rows, restored ?? write);
  await runBatch(rows, factory.cleared ?? write);
  await runBatch(rows, registry[key] ?? write);
}
