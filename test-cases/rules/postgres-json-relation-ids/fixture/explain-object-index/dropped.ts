import { query } from "@example/db";

export async function run(sql: string, values: unknown[]) {
  await query(sql);
  await query({
    text: "EXPLAIN (ANALYSE, RANGE_TABLE) INSERT INTO orders (details) VALUES ($1)",
    values,
  });
}
