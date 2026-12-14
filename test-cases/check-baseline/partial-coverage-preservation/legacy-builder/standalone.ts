import sql from "sql-template-strings";

export function build() {
  const statement = sql``;
  statement.append(sql`SELECT id FROM glazes`);
  return statement;
}
