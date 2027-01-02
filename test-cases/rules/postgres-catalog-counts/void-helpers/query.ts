import { read } from '@data-stores/psql'
import sql, { type SQLStatement } from 'sql-template-strings'

function appendCond(statement: SQLStatement, alias: string, userId: string | null): void {
  if (!userId) {
    statement.append(sql`false`)
    return
  }
  statement.append(sql`EXISTS (SELECT 1 FROM hidden WHERE object_id = `)
  statement.append(alias)
  statement.append(sql`.id)`)
}

function buildSubquery(source: 'walk' | 'walk_rows'): SQLStatement {
  return sql`SELECT id FROM `.append(source).append(sql` w`)
}

export async function run(rootId: string, userId: string | null) {
  const statement = sql`
    WITH RECURSIVE heads AS MATERIALIZED (SELECT id FROM posts WHERE id = ${rootId})
    SELECT h.id, `
  appendCond(statement, 'h', userId)
  statement.append(sql` AS is_hidden FROM (`)
  statement.append(buildSubquery('walk'))
  statement.append(sql`) w CROSS JOIN LATERAL (SELECT p.id FROM posts p WHERE p.parent_post_id = w.id) c`)
  return read(statement)
}
