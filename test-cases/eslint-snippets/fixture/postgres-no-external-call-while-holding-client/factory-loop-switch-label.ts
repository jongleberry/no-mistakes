import { beginTransaction, openCustomTransaction, runWithTransaction } from "./db";

const noop = () => {};
const afterCommit = () => {};
const cleanup = () => {};

export async function afterForOfReports(ids: string[], url: string) {
  await using tx = await beginTransaction();
  for (const id of ids) {
    await tx("SELECT $1", [id]);
  }
  await fetch(url);
}

export async function afterWhileReports(hasMore: () => boolean, url: string) {
  await using tx = await beginTransaction();
  while (hasMore()) {
    await tx("SELECT 1");
  }
  await fetch(url);
}

export async function afterSwitchReports(mode: string, url: string) {
  await using tx = await beginTransaction();
  switch (mode) {
    case "a":
      await tx("SELECT 1");
      break;
    default:
      await tx("SELECT 2");
  }
  await fetch(url);
}

export async function afterLabelReports(flag: boolean, url: string) {
  await using tx = await beginTransaction();
  work: {
    await tx("SELECT 1");
    if (flag) break work;
  }
  await fetch(url);
}

export async function callbackAfterForOfReports(ids: string[], url: string) {
  await runWithTransaction(undefined, async (tx) => {
    for (const id of ids) {
      await tx("SELECT $1", [id]);
    }
    await fetch(url);
  });
}

export async function customEndMethodIgnoresCommitInLoop(ids: string[], url: string) {
  const tx = await openCustomTransaction();
  for (const id of ids) {
    await tx("SELECT $1", [id]);
    await tx.commit();
  }
  await fetch(url);
}

export async function unawaitedRollbackCatchReports(url: string) {
  const tx = await beginTransaction();
  await tx("SELECT 1");
  tx.rollback().catch(noop);
  await fetch(url);
}

export async function unawaitedCommitThenFinallyReports(url: string) {
  const tx = await beginTransaction();
  await tx("SELECT 1");
  tx.commit().then(afterCommit).finally(cleanup);
  await fetch(url);
}
