import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
class C { static { (() => list.push(s))() } }
