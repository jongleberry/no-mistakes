import { query } from "@example/db";

export async function run(cond: boolean, sql: string, values: unknown[]) {
  await query("SELECT 1");
  await query(
    cond
      ? {
          text: "EXPLAIN (ANALYSE, RANGE_TABLE) INSERT INTO orders (details) VALUES ($1)",
          values,
        }
      : {
          text: sql,
          values,
        },
  );
}
