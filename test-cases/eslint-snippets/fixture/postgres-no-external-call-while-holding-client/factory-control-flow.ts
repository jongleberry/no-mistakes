import { beginTransaction } from "./db";

export async function earlyReturnHeld(skip: boolean, url: string) {
  await using tx = await beginTransaction();
  if (skip) {
    return await fetch(url);
  }
  await tx.commit();
  return null;
}

export async function tryFinallyInside(url: string) {
  const tx = await beginTransaction();
  try {
    await fetch(url);
  } finally {
    await tx.rollback();
  }
}

export async function catchBeforeRollback(url: string) {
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
