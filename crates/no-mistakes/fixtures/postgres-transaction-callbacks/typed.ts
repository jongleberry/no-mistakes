import { transaction, type TransactionQuery } from "@example/db";

export async function compare(caller: TransactionQuery) {
  await caller.query("SELECT id FROM items WHERE id = 1");
  await transaction(async (owned: TransactionQuery) => {
    await owned.query("SELECT id FROM items WHERE id = 2");
  });
}
