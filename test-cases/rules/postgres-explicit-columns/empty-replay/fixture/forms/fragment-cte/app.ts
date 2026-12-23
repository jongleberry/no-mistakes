import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function extend(q: SQLStatement) {
  q.append(sql`WITH recent AS (SELECT id FROM jobs) SELECT * FROM recent`);
  return query(q);
}
