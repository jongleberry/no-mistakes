import { query } from '@example/db'
import sql, { type SQLStatement } from 'sql-template-strings'

export function perItem(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
  }
  return query(statement)
}

export function oneStatementPerItem(ids: string[]) {
  for (const id of ids) {
    const statement = sql`SELECT owner_id FROM tasks WHERE false`
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
    query(statement)
  }
}

export function fixedSize() {
  const ids = ['first', 'second']
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
  }
  return query(statement)
}

export function unusedBuilder(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
  }
  return query(sql`SELECT 1`)
}

export function arrayBind(ids: string[]) {
  return query(sql`SELECT owner_id FROM tasks WHERE owner_id = ANY(${ids})`)
}

export function suppression(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    // no-mistakes-disable-next-line postgres-sql-shape-policy
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
  }
  return query(statement)
}

export function resetEachTime(ids: string[]) {
  let statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement = sql`SELECT owner_id FROM tasks WHERE false`
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
    query(statement)
  }
}

export function appendToParameter(ids: string[], statement: SQLStatement) {
  for (const id of ids) {
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
  }
  return query(statement)
}

export function unusedParameter(ids: string[], statement: SQLStatement) {
  for (const id of ids) {
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
  }
  return query(sql`SELECT 1`)
}

export function setOperationTail(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(sql` UNION ALL SELECT ${id} EXCEPT SELECT 'excluded'`)
  }
  return query(statement)
}

export function executorSuppression(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
  }
  // no-mistakes-disable-next-line postgres-sql-shape-policy
  return query(statement)
}

export function partlySuppressedExecutors(ids: string[], flag: boolean) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})`)
  }
  if (flag) {
    // no-mistakes-disable-next-line postgres-sql-shape-policy
    return query(statement)
  }
  return query(statement)
}

export function splitAppend(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(' UNION ALL SELECT ')
    statement.append(sql`${id}`)
    statement.append(' AS owner_id')
  }
  return query(statement)
}

export function splitAppendWithoutUnion(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE true`
  for (const id of ids) {
    statement.append(' AND owner_id = ')
    statement.append(sql`${id}`)
  }
  return query(statement)
}

export function blankAppends(ids: string[]) {
  const statement = sql`SELECT owner_id FROM tasks WHERE true`
  for (const id of ids) {
    statement.append(' ')
    statement.append('')
    statement.append(sql` `)
  }
  return query(statement)
}

export function partiallyRecoveredLoopAppend(ids: string[], flag: boolean, extra: SQLStatement) {
  const statement = sql`SELECT owner_id FROM tasks WHERE false`
  for (const id of ids) {
    statement.append(flag ? sql` UNION ALL (SELECT owner_id FROM tasks WHERE owner_id = ${id})` : extra)
  }
  return query(statement)
}
