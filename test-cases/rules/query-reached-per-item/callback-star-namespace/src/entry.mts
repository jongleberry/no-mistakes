import { write } from "@fixture/store";
import { cleanNs as passCleanNs, dirtyNs as passDirtyNs } from "./barrel-pass.mjs";
import { cleanNs as diamondCleanNs } from "./barrel-diamond.mjs";
import { cleanNs as shadowValueNs } from "./barrel-shadow-value.mjs";
import { cleanNs as shadowNs } from "./barrel-shadow-ns.mjs";
import { cleanNs as ambiguousNs } from "./barrel-ambiguous-ns.mjs";
import { cleanNs as ambiguousMixedNs } from "./barrel-ambiguous-mixed.mjs";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[]) {
  await runBatch(rows, passCleanNs.clean ?? write);
  await runBatch(rows, passDirtyNs.dirty);
  await runBatch(rows, diamondCleanNs.clean ?? write);
  await runBatch(rows, shadowValueNs.clean ?? write);
  await runBatch(rows, shadowNs.clean ?? write);
  await runBatch(rows, ambiguousNs.clean ?? write);
  await runBatch(rows, ambiguousNs.clean);
  await runBatch(rows, ambiguousMixedNs.clean ?? write);
}
