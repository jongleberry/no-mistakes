import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
function add() { return list.push(s) }
const added = add()
