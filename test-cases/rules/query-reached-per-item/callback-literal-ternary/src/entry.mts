import { write } from "@fixture/store";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

const clean = async (_id: string) => {};
const save = (id: string) => write(id);
const cleanHolder = { cb: clean };
const dirtyHolder = { cb: save };
declare function make(): { cb: Callback };
declare function makeMap(): Record<string, Callback>;

export async function run(rows: string[], flag: boolean, key: string) {
  await runBatch(rows, (false ? dirtyHolder : cleanHolder).cb);
  await runBatch(rows, (true ? cleanHolder : dirtyHolder).cb);
  await runBatch(rows, (0 ? dirtyHolder : cleanHolder)["cb"]);
  await runBatch(rows, ("ok" ? cleanHolder : dirtyHolder).cb);
  await runBatch(rows, (null ? dirtyHolder : cleanHolder).cb);
  await runBatch(rows, (0n ? dirtyHolder : cleanHolder).cb);
  await runBatch(rows, (0x0n ? dirtyHolder : cleanHolder).cb);
  await runBatch(rows, (1n ? cleanHolder : dirtyHolder).cb);
  await runBatch(rows, false ? save : clean);
  const foldedHolder = false ? dirtyHolder : cleanHolder;
  await runBatch(rows, foldedHolder.cb);
  await runBatch(rows, (false ? make() : cleanHolder).cb);
  await runBatch(rows, false ? makeMap()[key] : clean);

  await runBatch(rows, (true ? dirtyHolder : cleanHolder).cb);
  await runBatch(rows, (false ? cleanHolder : dirtyHolder).cb);
  await runBatch(rows, (flag ? dirtyHolder : cleanHolder).cb);
  await runBatch(rows, (true ? make() : cleanHolder).cb);
  await runBatch(rows, true ? makeMap()[key] : clean);
}
