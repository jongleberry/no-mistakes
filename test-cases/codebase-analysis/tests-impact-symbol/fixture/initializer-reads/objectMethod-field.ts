import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
const o = { add() { return list.push(s) } }
class C { static n = o.add() }
