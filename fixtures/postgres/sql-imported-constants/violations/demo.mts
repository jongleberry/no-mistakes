import type { TransactionQuery } from 'db'
import { names, type Name } from './names.mts'
export const joined = (query: TransactionQuery) =>
  query(`TRUNCATE ${names.map((n) => `${n}`).join(', ')}`)
export const arms = (query: TransactionQuery, name: Name, flag: boolean) =>
  query(flag ? `TRUNCATE ${name}` : `TRUNCATE fixed`)
