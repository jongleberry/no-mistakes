import { query, sql } from '@example/db'
import { visible, bypass } from './visibility'

export function filtered(id: number) {
  const statement = sql`SELECT t.id FROM stories s LEFT JOIN topics t ON t.id = s.topic_id`
  statement.append(sql` WHERE s.id = ${id} AND `)
  statement.append(visible())
  return query(statement)
}

export function unfiltered(id: number) {
  const statement = sql`SELECT t.id FROM stories s LEFT JOIN topics t ON t.id = s.topic_id`
  statement.append(sql` WHERE s.id = ${id} AND `)
  statement.append(bypass())
  return query(statement)
}
