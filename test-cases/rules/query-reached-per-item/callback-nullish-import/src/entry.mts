import { write } from "@fixture/store";
import * as factory from "./factory.mjs";
import { clean } from "./factory.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[], optional?: Callback) {
  await runBatch(rows, factory.clean ?? write);
  await runBatch(rows, clean ?? write);
  await runBatch(rows, factory.grouped.clean ?? write);
  await runBatch(rows, optional ?? write);
}
