import { beginTransaction, query } from "@example/db";

export async function lockJob(isolationLevel: string) {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
  await tx.query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [1]);
  await tx.commit();

  const readCommitted = await beginTransaction({ isolationLevel: "read committed" });
  // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
  await readCommitted.query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [1]);
  await readCommitted.commit();

  const unknown = await beginTransaction({ isolationLevel });
  // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
  await unknown.query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [1]);
  await unknown.rollback();

  await query(`
    BEGIN ISOLATION LEVEL SERIALIZABLE;
    -- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
    SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
    COMMIT;
  `, [1]);
}

export async function lockInCallback() {
  await beginTransaction(async (tx) => {
    // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
    await tx.query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [1]);
  }, { isolationLevel: "serializable" });
}

export async function lockAfterSettingIsolation() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
  await tx.query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [1]);
  await tx.commit();
}
