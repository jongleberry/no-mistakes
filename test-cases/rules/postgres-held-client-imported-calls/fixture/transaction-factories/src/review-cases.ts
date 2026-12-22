import { beginTransaction, type TxHandle } from "./db";

const conciseNotifyAsync = async (url: string) => fetch(url);
const conciseNotifySync = (url: string) => fetch(url);
const conciseNotifyChain = (url: string) => conciseNotifySync(url);
const conciseQuery = (query: TxHandle) => query("SELECT 1");

async function notify(url: string) {
  await fetch(url);
}

async function wrapperShadow(url: string, notify: (u: string) => Promise<void>) {
  await notify(url);
}

export async function conciseArrowHelpersReport(url: string) {
  await using query = await beginTransaction();
  await conciseNotifyAsync(url);
  await conciseNotifySync(url);
  await conciseNotifyChain(url);
  await query.commit();
}

export async function conciseArrowHelpersClean(url: string) {
  await using query = await beginTransaction();
  await conciseQuery(query);
  await query.commit();
  await conciseNotifyAsync(url);
  await conciseNotifyChain(url);
}

export async function returnIntoFinallyReports(url: string) {
  const tx = await beginTransaction();
  try {
    return await tx("SELECT 1");
  } finally {
    await fetch(url);
    await tx.commit();
  }
}

export async function throwIntoFinallyReports(url: string) {
  const tx = await beginTransaction();
  try {
    throw new Error("boom");
  } finally {
    await fetch(url);
    await tx.rollback();
  }
}

export async function catchReturnIntoFinallyReports(url: string) {
  const tx = await beginTransaction();
  try {
    await tx("SELECT 1");
  } catch {
    return null;
  } finally {
    await fetch(url);
    await tx.rollback();
  }
  return true;
}

export async function finallyAbruptClean(url: string) {
  const tx1 = await beginTransaction();
  try {
    await tx1.commit();
    return;
  } finally {
    await fetch(url);
  }
}

export async function scopedAwaitUsingBeforeFinallyClean(url: string) {
  try {
    await using tx = await beginTransaction();
    return await tx("SELECT 1");
  } finally {
    await fetch(url);
  }
}

export async function normalFallthroughAfterCommitClean(url: string) {
  const tx = await beginTransaction();
  try {
    await tx("SELECT 1");
    await tx.commit();
  } finally {
    console.log("done");
  }
  await fetch(url);
}

export async function shadowedByParamClean(
  url: string,
  notify: (u: string) => Promise<void>,
) {
  await using tx = await beginTransaction();
  await notify(url);
  await wrapperShadow(url, notify);
  await tx.commit();
}

export async function shadowedByInnerClean(url: string) {
  const notify = async () => {};
  await using tx = await beginTransaction();
  await notify();
  await tx.commit();
  void url;
}

export async function unshadowedTopLevelReports(url: string) {
  await using tx = await beginTransaction();
  await notify(url);
  await tx.commit();
}
