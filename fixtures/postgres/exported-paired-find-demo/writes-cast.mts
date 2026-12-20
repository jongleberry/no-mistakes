import { TARGETS } from './cast-written.mjs'

const widened = TARGETS as unknown as { table: string }[]
widened[0].table = 'delta_rows'
