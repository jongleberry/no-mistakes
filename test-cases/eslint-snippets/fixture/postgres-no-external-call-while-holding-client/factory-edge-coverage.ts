import { beginTransaction, runWithTransaction } from "./db";

const notifyArrow = async (query: (sql: string) => Promise<unknown>, url: string) => {
  await query("SELECT 1");
  await globalThis.fetch(url);
};

export async function edgePaths(flag: boolean, url: string) {
  let tx = await beginTransaction();
  try {
    await tx("SELECT 1");
    await tx.commit();
  } catch {
    // fell through without rollback
  }
  await fetch(url);
  const done = await tx.rollback();
  void done;
  tx = null as unknown as typeof tx;

  await using second = await beginTransaction();
  await notifyArrow(second, url);
  await second.commit();

  await runWithTransaction(undefined);

  await using third = await beginTransaction();
  if (flag) {
    await third.commit();
    return;
  } else {
    await third.rollback();
    return;
  }
}

export async function blockEarlyExit() {
  {
    await using tx = await beginTransaction();
    await tx("SELECT 1");
    return;
  }
}
