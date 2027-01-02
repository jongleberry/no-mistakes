import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
class C { static n = (() => list.push(s))() }
