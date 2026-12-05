import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(withTransaction) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select 1");
    return withTransaction(pool, async (inner) => {
      return inner.query("select 2");
    });
  });
}
