import { beginTransaction, type TransactionQuery } from "@example/db";

const work = async (tx: TransactionQuery, _ignored: unknown) => {
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [1]);
  await tx.query("UPDATE items SET qty = 1 WHERE id = $1", [1]);
};

export async function directCommitInArgument() {
  const tx = await beginTransaction();
  await work(tx, await tx.query("COMMIT"));
}

export async function queryBeforeDirectCommitArgument() {
  const tx = await beginTransaction();
  await tx.query("COMMIT", [
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [1]),
  ]);
}
