import { beginTransaction, openCustomTransaction } from "./db";

export async function unawaitedCommit(url: string) {
  const tx = await beginTransaction();
  tx.commit();
  await fetch(url);
}

export async function wrongCustomEndMethod(url: string) {
  const tx = await openCustomTransaction();
  await tx.commit();
  await fetch(url);
  await tx.finish();
}

export async function oneBranchEnd(approved: boolean, url: string) {
  const tx = await beginTransaction();
  if (approved) {
    await tx.commit();
  }
  await fetch(url);
}

export async function nestedBlockPlainConst(url: string) {
  {
    const tx = await beginTransaction();
    await tx("SELECT 1");
  }
  await fetch(url);
}
