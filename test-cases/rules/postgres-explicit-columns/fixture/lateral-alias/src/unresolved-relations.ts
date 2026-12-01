import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function viewMissingFromCatalog(extra: SQLStatement) {
  const q = sql`SELECT * FROM view_missing WHERE`;
  q.append(extra);
  return query(q);
}

export function interpolatedRelation(table: string) {
  return query(`SELECT * FROM ${table}`);
}
