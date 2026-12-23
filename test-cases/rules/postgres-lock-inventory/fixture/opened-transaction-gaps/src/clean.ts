import { beginTransaction } from "@example/db";

export async function claim() {
  const tx = await beginTransaction();
  try {
    await tx.query("SELECT id FROM jobs WHERE id = 1 FOR UPDATE");
    await tx.commit();
  } catch (error) {
    await tx.rollback(error);
  } finally {
    tx.release();
  }
}

export async function open() {
  const tx = await beginTransaction();
  return tx;
}

export async function inspect() {
  const tx = await beginTransaction();
  console.log(tx.id);
  if (tx.done) return;
  if (tx) await tx.query("SELECT 1");
}

export async function forget() {
  let tx = await beginTransaction();
  await tx.commit();
  tx = undefined;
}

export async function close() {
  const tx = await beginTransaction();
  try {
    await tx.query("SELECT 1");
  } finally {
    await tx.commit();
    await tx.client.release();
    await client.release();
  }
}

export async function closure() {
  const tx = await beginTransaction();
  const read = async () => tx.query("SELECT 1");
  await read();
  await tx.commit();
}
