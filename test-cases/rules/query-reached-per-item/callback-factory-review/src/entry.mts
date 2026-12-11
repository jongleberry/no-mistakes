import { write } from "@fixture/store";
import * as factory from "./factory.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

function makeCallback(): Callback {
  return (id) => write(id);
}

export async function run(rows: string[], optional?: Callback) {
  await runBatch(rows, factory.opaque);
  await runBatch(rows, factory.proven);
  await runBatch(rows, factory.grouped.run);
  await runBatch(rows, optional ?? makeCallback());
  const clean = async () => {};
  await runBatch(rows, clean ?? makeCallback());
  await runBatch(rows, write);
}
