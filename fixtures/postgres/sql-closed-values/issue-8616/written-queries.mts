import { read } from 'db'
import { names } from './written-names.mts'
export const written = () =>
  read(`SELECT * FROM (${names.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
