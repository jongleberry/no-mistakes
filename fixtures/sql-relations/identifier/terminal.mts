import sql from 'sql-template-strings'
import {pick} from './helpers.mts'
export function read(config) {
  const table = pick(null, config.source)
  const query = sql`SELECT * FROM `
  query.append(table)
  return query
}
export function qualified(config) {
  const query = sql`SELECT * FROM `
  query.append(pick(null, config.schema))
  query.append('.items')
  return query
}
