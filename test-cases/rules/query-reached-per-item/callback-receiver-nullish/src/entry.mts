import { write } from "@fixture/store";
import { exportedSafe } from "./registry.mjs";

type Callback = (id: string) => Promise<void>;
type Registry = { cb: Callback };

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

const clean = async (_id: string) => {};
const safeLocal: Registry = { cb: clean };
declare function make(): Registry;

export async function run(rows: string[], flag: boolean, maybeRegistry?: Registry) {
  await runBatch(rows, (maybeRegistry ?? make()).cb);
  await runBatch(rows, ((flag ? safeLocal : null) ?? make()).cb);
  await runBatch(rows, (maybeRegistry || make()).cb);
  await runBatch(rows, (flag ? safeLocal : make()).cb);
  await runBatch(rows, ({ cb: clean } ?? make()).cb);
  await runBatch(rows, (safeLocal ?? make()).cb);
  await runBatch(rows, (exportedSafe ?? make()).cb);
  await runBatch(rows, (maybeRegistry ?? { cb: write }).cb);
  const chosen = maybeRegistry ?? make();
  await runBatch(rows, chosen.cb);
  const provenChosen = safeLocal ?? make();
  await runBatch(rows, provenChosen.cb);
  await runBatch(
    rows,
    ((flag ? { cb: undefined as unknown as Callback } : null) ?? { cb: clean }).cb ??
      ((id: string) => write(id)),
  );
  await runBatch(
    rows,
    ((flag ? { cb: 0 as unknown as Callback } : null) || { cb: clean }).cb ||
      ((id: string) => write(id)),
  );
  await runBatch(rows, await (maybeRegistry ?? { cb: clean }).cb);
}
