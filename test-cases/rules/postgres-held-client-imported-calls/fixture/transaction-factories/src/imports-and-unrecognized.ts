import * as db from "./db";
import { beginTransaction as startTx } from "./db";
import { beginTransaction as otherBegin } from "./other-db";
import { startOrderTx } from "./reexport";

async function localBeginTransaction() {
  return {
    commit: async () => {},
    [Symbol.asyncDispose]: async () => {},
  };
}

export async function aliasedImportReports(url: string) {
  await using tx = await startTx();
  await fetch(url);
  await tx.commit();
}

export async function aliasedImportClean(url: string) {
  await using tx = await startTx();
  await tx.commit();
  await fetch(url);
}

export async function namespaceImportReports(url: string) {
  await using tx = await db.beginTransaction();
  await fetch(url);
  await tx.commit();
}

export async function namespaceImportClean(url: string) {
  await using tx = await db.beginTransaction();
  await tx.commit();
  await fetch(url);
}

export async function reexportedFactoryReports(url: string) {
  await using tx = await startOrderTx();
  await fetch(url);
  await tx.commit();
}

export async function reexportedFactoryClean(url: string) {
  await using tx = await startOrderTx();
  await tx.commit();
  await fetch(url);
}

export async function unconfiguredSameNameQuiet(url: string) {
  await using tx1 = await otherBegin();
  await fetch(url);
  await tx1.commit();

  await using tx2 = await localBeginTransaction();
  await fetch(url);
  await tx2.commit();
}

export async function dynamicEndMethodStillHeld(url: string, method: "commit" | "rollback") {
  const tx = await startTx();
  await tx[method]();
  await fetch(url);
}

export async function unrecognizedFormsUnmatched(
  url: string,
  pickFactory: () => typeof startTx,
) {
  const pending = startTx();
  await fetch(url);
  await pending;

  const { commit } = await startTx();
  await fetch(url);
  await commit();

  const factory = pickFactory();
  const dynamicTx = await factory();
  await fetch(url);
  await dynamicTx.commit();
}
