import sql, { type SQLStatement } from "sql-template-strings";

export function addWhere(statement: SQLStatement, condition: SQLStatement) {
  statement.append(sql` WHERE `).append(condition);
}
export function addActive(statement: SQLStatement) {
  statement.append(sql` WHERE active`);
}
