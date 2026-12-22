import { beginTransaction } from "./db";

export async function committedBeforeReturnClean(url: string) {
  const tx = await beginTransaction();
  try {
    await tx.commit();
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

export async function returnIntoFinallyRollbackOnlyClean() {
  const tx = await beginTransaction();
  try {
    return await tx("SELECT 1");
  } finally {
    await tx.rollback();
  }
}
