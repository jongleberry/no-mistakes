import { read } from '@data-stores/psql'
export function excludedDynamic(sql: string) {
  return read(sql, [])
}
