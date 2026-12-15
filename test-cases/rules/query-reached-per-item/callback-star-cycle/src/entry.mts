import { write } from "@fixture/store";
import { cleanNs as cycleCleanNs } from "./cycle-a.mjs";
import { cleanNs as conflictNs } from "./conflict-a.mjs";
import { cleanNs as unresolvedNs } from "./unresolved-a.mjs";
import { cleanNs as deepNs } from "./deep-1.mjs";
import { cleanNs as emptyNs } from "./empty-a.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[]) {
  await runBatch(rows, cycleCleanNs.clean ?? write);
  await runBatch(rows, conflictNs.clean ?? write);
  await runBatch(rows, unresolvedNs.clean ?? write);
  await runBatch(rows, deepNs.clean ?? write);
  await runBatch(rows, emptyNs.clean ?? write);
}
