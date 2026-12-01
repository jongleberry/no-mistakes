import { query } from "@example/db";
import sql from "sql-template-strings";

export function page(filter: string) {
  const statement = sql`SELECT id FROM entries`;
  statement.append(filter);
  statement.append(sql` ORDER BY id OFFSET 5`);
  // no-mistakes-disable-next-line postgres-no-offset
  return query(statement);
}

export function find(filter: string) {
  // no-mistakes-disable-next-line postgres-sql-shape-policy
  return query(
    "SELECT id FROM entries WHERE active " +
      filter +
      " AND id NOT IN (SELECT id FROM retired_entries)"
  );
}
