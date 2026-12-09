import { transaction, type TransactionQuery } from "@example/db";

declare function opaque(input: unknown): Promise<void>;

export async function escapedCallback() {
  await transaction(async (tx: TransactionQuery) => {
    await opaque({ tx });
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [1]);
    await tx.query("UPDATE items SET qty = 1 WHERE id = $1", [1]);
  });
}

export async function spreadEscapedCallback() {
  await transaction(async (tx: TransactionQuery) => {
    await opaque(...[tx]);
    await tx.query("SELECT id FROM spread_items WHERE id = $1 FOR UPDATE", [1]);
    await tx.query("UPDATE spread_items SET qty = 1 WHERE id = $1", [1]);
  });
}
