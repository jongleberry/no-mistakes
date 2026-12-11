import { write } from "@fixture/store";
import { factory } from "./barrel.mjs";
import defaultClean, { clean } from "./factory.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[], flag: boolean, key: string, optional?: Callback) {
  const registry: Record<string, Callback | undefined> = { clean };
  await runBatch(rows, optional ?? (flag ? write : clean));
  await runBatch(rows, flag ? (clean ?? write) : clean);
  await runBatch(rows, defaultClean ?? write);
  await runBatch(rows, factory.clean ?? write);
  await runBatch(rows, flag ? (registry[key] ?? write) : clean);
}
