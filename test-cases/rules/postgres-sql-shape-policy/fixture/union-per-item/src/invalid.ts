import { query } from '@example/db'
import sql, { type SQLStatement } from 'sql-template-strings'

export function invalidLoopAppend(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(sql` UNION ALL (SELECT ${id} FROM`)
  }
  return query(statement)
}

export function unresolvedLoopAppend(ids: string[], arm: SQLStatement) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(arm)
  }
  return query(statement)
}

export function splitLoopAppend(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(' UNION ALL SELECT ')
    statement.append(sql`${id}`)
    statement.append(' AS owner_id')
  }
  return query(statement)
}

export function blankLoopAppends(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE true`
  for (const id of ids) {
    statement.append(' ')
    statement.append('')
  }
  return query(statement)
}

export function unknownTagAppend(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE true`
  for (const id of ids) {
    statement.append(makeArm``)
  }
  return query(statement)
}

export function interpolatedLoopAppend(ids: string[], extra: string) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = 1 ${extra})`)
  }
  return query(statement)
}

export function partlyReadLoopAppend(ids: string[], flag: boolean, extra: SQLStatement) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(flag ? sql` UNION ALL (SELECT ${id} FROM` : extra)
  }
  return query(statement)
}
