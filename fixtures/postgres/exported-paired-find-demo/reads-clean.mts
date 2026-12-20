import { TARGETS } from './clean.mjs'

export const count = TARGETS.length
export const first = TARGETS[0].table
export const tables = TARGETS.map(target => target.table)
export type Table = (typeof TARGETS)[number]['table']
