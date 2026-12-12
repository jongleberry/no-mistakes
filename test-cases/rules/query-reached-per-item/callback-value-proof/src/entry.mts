import { write } from "@fixture/store";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

const clean = async () => {};

export async function run(rows: string[], flag: boolean, optional?: Callback) {
  await runBatch(rows, (await (async () => {})) ?? write);
  await runBatch(rows, ((flag ? clean : null) ?? clean) ?? write);
  await runBatch(rows, ((flag ? clean : null) ?? optional) ?? write);
  await runBatch(rows, ((flag ? clean : false) ?? clean) || write);
}
