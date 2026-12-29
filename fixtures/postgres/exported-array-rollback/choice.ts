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

export async function singlePlan(id: number) {
  await rolledBack(async () => {
    await direct(`EXPLAIN ANALYZE DELETE FROM orders WHERE id = ${id}`);
    await indirect(`EXPLAIN ANALYZE DELETE FROM orders WHERE id = ${id}`);
  });
}
