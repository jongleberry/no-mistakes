import { query, transaction } from "@example/db";
import type { TransactionQuery } from "@example/db/types";

declare function userInput(): string;

export async function runEmbeddedQueries() {
  await query(`
    WITH recent_orders AS MATERIALIZED (
      SELECT id, account_id FROM orders
    )
    SELECT DISTINCT account_id FROM recent_orders
    UNION
    SELECT account_id FROM accounts
  `);

  await query(`
    SELECT orders.id
    FROM orders
    JOIN LATERAL (
      SELECT order_id FROM order_items WHERE order_items.order_id = orders.id
    ) items ON true
  `);

  await query(`
    WITH RECURSIVE lineage(id) AS (
      SELECT id FROM accounts
      UNION ALL
      SELECT accounts.id FROM accounts JOIN lineage ON accounts.parent_id = lineage.id
    )
    SELECT id FROM lineage
  `);

  const tx = await transaction();
  await tx(`
    SELECT DISTINCT account_id FROM orders
  `);

  await query(`SELECT id FROM orders ${userInput()}`);
}

export async function runTypedEmbeddedQuery(typedQuery: TransactionQuery) {
  await typedQuery(`
    SELECT DISTINCT account_id FROM accounts
  `);
}
