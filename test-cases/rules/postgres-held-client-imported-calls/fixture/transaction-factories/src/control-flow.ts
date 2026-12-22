import { beginTransaction, openCustomTransaction } from "./db";

export async function plainConstUnawaitedCommit(url: string) {
  const tx = await beginTransaction();
  tx.commit();
  await fetch(url);
}

export async function plainConstEndedClean(url: string) {
  const tx1 = await beginTransaction();
  await tx1.rollback();
  await fetch(url);

  const tx2 = await beginTransaction();
  tx2.release();
  await fetch(url);

  const tx3 = await beginTransaction();
  await tx3[Symbol.asyncDispose]();
  await fetch(url);

  const tx4 = await beginTransaction();
  tx4[Symbol.dispose]();
  await fetch(url);
}

export async function customEndMethods(url: string) {
  const tx = await openCustomTransaction();
  await tx.commit();
  await fetch(url);
  await tx.finish();
}

export async function customEndMethodsClean(url: string) {
  const tx = await openCustomTransaction();
  await tx.finish();
  await fetch(url);
}

export async function oneBranchCommit(approved: boolean, url: string) {
  const tx = await beginTransaction();
  if (approved) {
    await tx.commit();
  }
  await fetch(url);
}

export async function bothBranchesEndClean(approved: boolean, url: string) {
  const tx = await beginTransaction();
  if (approved) {
    await tx.commit();
  } else {
    await tx.rollback();
  }
  await fetch(url);
}

export async function earlyReturnWhileHeld(skip: boolean, url: string) {
  await using tx = await beginTransaction();
  if (skip) {
    return await fetch(url);
  }
  await tx.commit();
  return null;
}

export async function earlyReturnAfterRollbackClean(skip: boolean, url: string) {
  const tx = await beginTransaction();
  if (skip) {
    await tx.rollback();
    return;
  }
  await tx.commit();
  await fetch(url);
}

export async function throwCatchBeforeRollback(url: string) {
  const tx = await beginTransaction();
  try {
    await tx("UPDATE orders SET state = 'pending'");
    await tx.commit();
  } catch (err) {
    await fetch(url);
    await tx.rollback();
    throw err;
  }
}

export async function throwCatchAfterRollbackClean(url: string) {
  const tx = await beginTransaction();
  try {
    await tx("UPDATE orders SET state = 'pending'");
    await tx.commit();
  } catch (err) {
    await tx.rollback();
    await fetch(url);
    throw err;
  }
}

export async function tryAwaitUsingDisposesBeforeCatchClean(url: string) {
  try {
    await using tx = await beginTransaction();
    await tx("UPDATE orders SET state = 'pending'");
    throw new Error("conflict");
  } catch {
    await fetch(url);
  }
}

export async function tryWithFinallyReportsInside(url: string) {
  const tx = await beginTransaction();
  try {
    await fetch(url);
  } finally {
    await tx.rollback();
  }
}

export async function tryWithFinallyCleanAfter(url: string) {
  const tx = await beginTransaction();
  try {
    await tx("SELECT 1");
  } finally {
    await tx.rollback();
  }
  await fetch(url);
}

export async function nestedBlockPlainConstLeaks(url: string) {
  {
    const tx = await beginTransaction();
    await tx("SELECT 1");
  }
  await fetch(url);
}
