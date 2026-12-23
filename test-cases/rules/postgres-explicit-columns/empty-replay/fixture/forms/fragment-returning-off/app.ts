import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function extend(q: SQLStatement) {
  q.append(sql`UPDATE jobs SET id = id RETURNING *`);
  return query(q);
}
