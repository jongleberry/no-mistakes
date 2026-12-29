import { query as direct } from "@synthetic/store";
import { query as indirect } from "./index";
import { rolledBack } from "@synthetic/testing";

export async function inspect(known: boolean, sql: string) {
  await rolledBack(async () => {
    await direct(known ? { text: "EXPLAIN ANALYZE DELETE FROM orders" } : { text: sql });
    await indirect(known ? { text: "EXPLAIN ANALYZE DELETE FROM orders" } : { text: sql });
  });
  await direct(known ? { text: "EXPLAIN ANALYZE DELETE FROM orders" } : { text: sql });
  await indirect(known ? { text: "EXPLAIN ANALYZE DELETE FROM orders" } : { text: sql });
}
