import { exportedCallback, opaqueCallback } from "./barrel.mjs";
import { write } from "./db.mjs";
import { makeCallback } from "./factory.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

function makeLocalCallback(): Callback {
  return (id) => write("UPDATE tasks SET seen = true WHERE id = $1", id);
}

async function loadCallback(): Promise<Callback> {
  return makeLocalCallback();
}

export async function run(rows: string[]) {
  await runBatch(rows, makeLocalCallback());
  await runBatch(rows, await loadCallback());
  const callback = makeCallback();
  await runBatch(rows, callback);
  await runBatch(rows, exportedCallback);
  await runBatch(rows, opaqueCallback);
  await runBatch(rows, async () => {});
  await runBatch(rows, (id) => write("UPDATE tasks SET seen = true WHERE id = $1", id));
}
