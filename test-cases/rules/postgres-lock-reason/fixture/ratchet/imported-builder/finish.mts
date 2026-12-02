import type { SQLStatement } from "sql-template-strings";

export function finish(statement: SQLStatement) {
  statement.append(" /* Execute now. */");
  return statement;
}
