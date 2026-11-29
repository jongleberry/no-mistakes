import { query } from "@example/db";
import sql from "sql-template-strings";

const rowLock = " FOR UPDATE";

export async function first() {
  const statement = sql`SELECT id FROM jobs`;
  statement.append(rowLock);
  return await query(statement);
}

export async function second() {
  const statement = sql`SELECT id FROM orders`;
  statement.append(rowLock);
  return await query(statement);
}
