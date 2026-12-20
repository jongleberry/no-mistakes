import { TARGETS } from './paired-param.mjs'

export const tables = TARGETS.map((target, index) => `${index}:${target.table}`)
