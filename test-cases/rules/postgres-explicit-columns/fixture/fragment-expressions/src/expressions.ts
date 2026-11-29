import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function expressions(extra: SQLStatement) {
  const q = sql`SELECT SUBSTRING((SELECT * FROM entries) FROM 1)`;
  q.append(", TRIM((SELECT * FROM entries))");
  q.append(", POSITION('x' IN (SELECT * FROM entries))");
  q.append(", (SELECT * FROM entries) AT TIME ZONE 'UTC'");
  q.append(', (SELECT * FROM entries) COLLATE "C"');
  q.append(", (SELECT * FROM entries) SIMILAR TO 'x'");
  q.append(", (SELECT * FROM entries)->'id'");
  q.append(", ((SELECT * FROM entries)).id");
  q.append(extra);
  return query(q);
}
