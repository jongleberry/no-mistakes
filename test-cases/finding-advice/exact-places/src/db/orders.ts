import sql, { type SQLStatement } from "sql-template-strings";
import { query } from "@example/db";

export const list = () => query(`SELECT id FROM orders WHERE =`);

export function open(): SQLStatement {
  return sql`SELECT id FROM orders WHERE =`;
}
