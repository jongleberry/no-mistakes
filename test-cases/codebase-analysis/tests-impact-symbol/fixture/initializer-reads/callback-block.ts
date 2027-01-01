import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
class C { static { [1].forEach(() => list.push(s)) } }
