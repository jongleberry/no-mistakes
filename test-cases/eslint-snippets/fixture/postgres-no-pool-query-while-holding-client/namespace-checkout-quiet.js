import { Pool } from "pg";
import * as db from "./order-lines";

const poolA = new Pool({ host: "a.example.invalid" });
const poolB = new Pool({ host: "b.example.invalid" });

export async function quietNamespace(id) {
  const client = await poolA.connect();
  try {
    await db.loadHeldLines(poolB, id);
    await db.withTransaction(poolB, async (tx) => tx.query("select 1"));
    return await db.unconfiguredHelper(poolA, id);
  } finally {
    client.release();
  }
}
