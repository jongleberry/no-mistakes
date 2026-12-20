import type { TARGETS } from './types-only.mjs'
import { type TARGETS as Lists, touch } from './types-only.mjs'
export type { TARGETS as Exported } from './types-only.mjs'
export { touch as again } from './types-only.mjs'
export type * from './types-only.mjs'

export type Row = (typeof TARGETS)[number] | (typeof Lists)[number]
export const run = touch
