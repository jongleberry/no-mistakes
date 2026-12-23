import { read } from 'db'
import { clean } from './clean.mts'
import { clean as through } from './clean-barrel.mts'
export const cleanList = () =>
  read(`SELECT * FROM (${clean.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
export const cleanBarrel = () =>
  read(`SELECT * FROM (${through.map((t) => `SELECT id FROM ${t}`).join(' UNION ALL ')}) u`, [])
