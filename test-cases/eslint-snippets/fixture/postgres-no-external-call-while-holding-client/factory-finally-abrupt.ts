import { beginTransaction } from "./db";

export async function returnIntoFinally(url: string) {
  const tx = await beginTransaction();
  try {
    return await tx("SELECT 1");
  } finally {
    await fetch(url);
    await tx.commit();
  }
  await fetch(url);
}

export async function throwIntoFinally(url: string) {
  const tx = await beginTransaction();
  try {
    throw new Error("boom");
  } finally {
    await fetch(url);
    await tx.rollback();
  }
}

export async function catchReturnIntoFinally(url: string) {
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

export async function catchThrowIntoFinally(url: string) {
  const tx = await beginTransaction();
  try {
    await tx("SELECT 1");
  } catch (err) {
    throw err;
  } finally {
    await fetch(url);
    await tx.rollback();
  }
}
