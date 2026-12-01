import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function inlineSpreadAppend(columns: SQLStatement[]) {
  const q = sql`SELECT o.id`;
  return query(
    q
      .append(...columns)
      .append(sql` FROM orders o JOIN LATERAL (`)
      .append(sql`SELECT * FROM users WHERE id = o.user_id`)
      .append(") u ON TRUE"),
  );
}

export function parenthesisInStringLiteralBlocksNarrowing(extra: SQLStatement) {
  const q = sql`SELECT o.id FROM orders o JOIN LATERAL (`;
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE WHERE o.note = '(' ");
  q.append(extra);
  return query(q);
}
