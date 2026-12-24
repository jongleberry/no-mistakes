import sql, { type SQLStatement } from "sql-template-strings";

export function orderById(id: string) {
  return sql`SELECT id FROM orders WHERE id = ${id}`;
}

export function orderColumns() {
  return "id, status";
}

export function lockRows(statement: SQLStatement) {
  statement.append(sql` FOR UPDATE`);
}

export function lockWhen(statement: SQLStatement, exclusive: boolean) {
  if (exclusive) {
    statement.append(sql` FOR UPDATE`);
  }
}

export function appendTail(statement: SQLStatement, tail: SQLStatement) {
  statement.append(tail);
}

export function lockTail({ tail }: { tail: SQLStatement }) {
  tail.append(sql` FOR UPDATE`);
}

export function logStatement(statement: SQLStatement) {
  console.log("query", statement.text);
}

export function logEntry(entry: { statement: SQLStatement; label: string }) {
  console.log(`${entry.label}: ${entry.statement.text}`);
}

export function countOf(statement: SQLStatement) {
  return sql`SELECT count(*) FROM (${statement}) AS matches`;
}

export function loggedInside(id: string) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id} FOR UPDATE`;
  logStatement(statement);
  logEntry({ statement, label: "inside" });
  console.log({ statement });
  return statement;
}
