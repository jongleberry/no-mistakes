import { read } from 'db'
import { names } from './unused-names.mts'
export const unused = () =>
  read(`SELECT * FROM (${names.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
