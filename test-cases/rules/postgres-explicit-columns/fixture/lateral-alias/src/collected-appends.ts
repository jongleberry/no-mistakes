import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function initializerAppendBeforeLateral(columns: SQLStatement) {
  const q = sql`SELECT o.id`.append(columns).append(sql` FROM orders o JOIN LATERAL (`);
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}

export function expressionChainAppendBeforeLateral(columns: SQLStatement) {
  return query(
    sql`SELECT o.id`
      .append(columns)
      .append(sql` FROM orders o JOIN LATERAL (`)
      .append(sql`SELECT * FROM users WHERE id = o.user_id`)
      .append(") u ON TRUE"),
  );
}
