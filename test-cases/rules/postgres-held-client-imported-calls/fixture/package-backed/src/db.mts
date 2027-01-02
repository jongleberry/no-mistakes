import { createPsql } from '@x/pg-kit'
const psql = createPsql()
export async function beginTransaction(options?: object) {
  return await psql.beginTransaction(options)
}
