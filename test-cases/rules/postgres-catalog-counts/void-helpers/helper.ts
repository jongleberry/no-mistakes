import sql, { type SQLStatement } from 'sql-template-strings'
export const appendCond = (statement: SQLStatement, alias: string, userId: string | null): void => {
  if (!userId) {
    statement.append(sql`false`)
    return
  }
  statement.append(sql`EXISTS (SELECT 1 FROM hidden WHERE object_id = `)
  statement.append(alias)
  statement.append(sql`.id)`)
}
