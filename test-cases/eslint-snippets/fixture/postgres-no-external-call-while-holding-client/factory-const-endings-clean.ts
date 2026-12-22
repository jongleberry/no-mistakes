import { beginTransaction, openCustomTransaction } from "./db";

export async function endedClean(approved: boolean, skip: boolean, url: string) {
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

  const custom = await openCustomTransaction();
  await custom.finish();
  await fetch(url);

  const branched = await beginTransaction();
  if (approved) {
    await branched.commit();
  } else {
    await branched.rollback();
  }
  await fetch(url);

  const guarded = await beginTransaction();
  if (skip) {
    await guarded.rollback();
    return;
  }
  await guarded.commit();
  await fetch(url);

  const managed = await beginTransaction();
  try {
    await managed("SELECT 1");
  } finally {
    await managed.rollback();
  }
  await fetch(url);
}
