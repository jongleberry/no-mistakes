import sql from 'sql-template-strings'
import { query } from '@example/db'
import { start, reused } from './start.mjs'

export function search(flag: boolean, id: number, tail: string) {
  const byId = start()
  byId.append(sql` WHERE active`)
  if (flag) byId.append(sql` AND id = ${id}`)
  byId.append(sql` ORDER BY id`)
  query(byId)

  const paged = start().append(sql` WHERE active`)
  if (flag) paged.append(sql` OFFSET 3`)
  query(paged)

  const dynamic = start()
  if (flag) dynamic.append(tail)
  query(dynamic)

  const shared = reused()
  if (flag) shared.append(sql` WHERE active`)
  query(shared)

  const escaped = start()
  const alias = escaped
  alias.append(tail)
  if (flag) escaped.append(sql` WHERE active`)
  query(escaped)
}

export function existing() {
  const statement = start().append(sql` OFFSET 4`)
  query(statement)
  query(start().append(sql` OFFSET 5`))
}
