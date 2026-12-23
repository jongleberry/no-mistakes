import sql, { type SQLStatement } from "sql-template-strings";

export function live(): SQLStatement {
  return sql`SELECT id FROM jobs WHERE email IS NULL OR email = ${1}`;
}
