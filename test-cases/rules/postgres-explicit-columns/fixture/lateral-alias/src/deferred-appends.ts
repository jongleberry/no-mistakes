import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function forEachAppendInProjection(columns: SQLStatement[]) {
  const q = sql`SELECT o.id`;
  columns.forEach((column) => q.append(column));
  q.append(sql` FROM orders o JOIN LATERAL (`);
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}

export function nestedFunctionAppendInProjection(column: SQLStatement) {
  const q = sql`SELECT o.id`;
  const addColumn = () => {
    q.append(column);
  };
  addColumn();
  q.append(sql` FROM orders o JOIN LATERAL (`);
  q.append(sql`SELECT * FROM users WHERE id = o.user_id`);
  q.append(") u ON TRUE");
  return query(q);
}
