// The same import, and the callback uses the client it is given.
import { withTx } from "../packages/tx";
import { pool } from "./db";

export async function relativeQuiet() {
  await withTx(pool, async (tx) => {
    await tx.query("SELECT 1");
  });
}
