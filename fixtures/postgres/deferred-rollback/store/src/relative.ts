import type { TxExecutor } from "./transaction";
import { rolledBack } from "@synthetic/testing";

export async function relative(run: TxExecutor) {
  await rolledBack(async () => {
    await run({ text: "EXPLAIN ANALYZE UPDATE orders SET active = true" });
  });
  await run("BEGIN");
  try {
    await run("EXPLAIN ANALYZE DELETE FROM orders");
  } finally {
    await run("ROLLBACK");
  }
  await run({ text: "EXPLAIN ANALYZE UPDATE orders SET active = true" });
}
