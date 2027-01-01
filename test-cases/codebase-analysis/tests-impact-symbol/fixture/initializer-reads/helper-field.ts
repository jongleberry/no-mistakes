import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
function add() { return list.push(s) }
class C { static n = add() }
