import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
const added = (() => list.push(s))()
