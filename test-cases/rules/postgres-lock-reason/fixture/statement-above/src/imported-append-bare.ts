import { query } from '@app/db'
import sql from 'sql-template-strings'
import { baseSql } from './base'

function statement(id: string) {
  return baseSql(id).append(sql` FOR UPDATE`)
}
export const run = (id: string) => query(statement(id))
