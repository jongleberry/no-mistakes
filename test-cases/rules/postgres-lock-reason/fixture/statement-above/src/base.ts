import sql from 'sql-template-strings'

export function baseSql(id: string) {
  return sql`SELECT m.id FROM members m WHERE m.id = ${id}`
}
