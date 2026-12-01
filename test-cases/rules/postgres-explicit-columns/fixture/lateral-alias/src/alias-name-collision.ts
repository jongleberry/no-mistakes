import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function aliasResolvesToPhysicalTableDespiteDerivedNameClash(filter: SQLStatement) {
  const q = sql`SELECT r.* FROM users x CROSS JOIN LATERAL (SELECT `;
  q.append(sql`x.*`);
  q.append(sql`) r CROSS JOIN (SELECT 1) users`);
  q.append(filter);
  return query(q);
}
