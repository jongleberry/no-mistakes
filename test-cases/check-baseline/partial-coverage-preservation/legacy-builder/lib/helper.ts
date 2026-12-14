import sql, { SQLStatement } from "sql-template-strings";

export function appendFilter(statement: SQLStatement) {
  statement.append(sql` WHERE active = true`);
}
