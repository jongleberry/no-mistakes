import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function extend(q: SQLStatement) {
  q.append(sql`SELECT * FROM jobs`);
  return query(q);
}
