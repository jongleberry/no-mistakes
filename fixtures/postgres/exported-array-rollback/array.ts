import { query as direct } from "@synthetic/store";
import { query as indirect } from "./index";
import { rolledBack } from "@synthetic/testing";

export const columns = ["opened_at", "closed_at"] as const;

export async function inspect(name: string) {
  const column = columns.find(key => key === name);
  if (!column) throw new Error(name);
  await direct(`SELECT ${column} FROM orders`);
  await rolledBack(async () => {
    await direct({ text: "EXPLAIN ANALYZE UPDATE orders SET active = true" });
    await indirect({ text: "EXPLAIN ANALYZE UPDATE orders SET active = true" });
  });
}
