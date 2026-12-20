import { TARGETS } from './referenced.mjs'

declare function show(row: { table: string }): string
export const shown = TARGETS.map(show)
