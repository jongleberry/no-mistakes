import { query } from "@example/db";
import sql from "sql-template-strings";

const firstLock = " FOR UPDATE", secondLock = " FOR UPDATE";

export async function first() {
  const statement = sql`SELECT id FROM jobs`;
  statement.append(firstLock);
  return await query(statement);
}

export async function second() {
  const statement = sql`SELECT id FROM orders`;
  statement.append(secondLock);
  return await query(statement);
}
