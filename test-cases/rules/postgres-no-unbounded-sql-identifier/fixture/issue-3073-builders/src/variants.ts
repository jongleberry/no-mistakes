import sql, { SQL as namedSql } from 'sql-template-strings'
import { read } from 'db'

export function appendAfterDeclaration(id: string, extra: boolean) {
  const appendedStatement = sql`id FROM items WHERE id = ${id}`
  if (extra) appendedStatement.append(sql` AND active = ${true}`)
  appendedStatement.append(sql` ORDER BY id LIMIT ${10}`)
  return read(`SELECT ${appendedStatement.text}`, appendedStatement.values)
}

export function copyNamedFragment(id: string) {
  const fragment = namedSql`id FROM items WHERE id = ${id}`
  const namedStatement = namedSql``.append(fragment)
  return read(`SELECT ${namedStatement.text}`, namedStatement.values)
}
