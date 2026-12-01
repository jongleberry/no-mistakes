import type { TransactionQuery } from "@example/db";

export async function setSerializable(query: TransactionQuery) {
  await query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
}
