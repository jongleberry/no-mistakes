import { beginTransaction, registerAfterCommit } from "@example/db";
import { forward, invalidate } from "@example/cache";

export async function refresh(sql: string) {
  const query = await beginTransaction();
  registerAfterCommit(query, () => invalidate(["sample"]));
  await query<Row>(sql);
}

export async function relay(sql: string) {
  const query = await beginTransaction();
  await forward(query, sql);
}
