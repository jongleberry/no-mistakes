import { write } from "@fixture/store";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

const clean = async () => {};

export async function run(rows: string[], useClean: boolean, optional?: Callback) {
  const thenable = { then(resolve: (value: undefined) => void) { resolve(undefined); } };
  await runBatch(rows, (await (useClean ? clean : thenable)) ?? write);
  await runBatch(rows, optional ?? (clean || write));
  await runBatch(rows, optional || write);
  await runBatch(rows, (write && clean) ?? clean);
  await runBatch(rows, (null && write) ?? clean);
  await runBatch(rows, (clean && write) ?? clean);
}
