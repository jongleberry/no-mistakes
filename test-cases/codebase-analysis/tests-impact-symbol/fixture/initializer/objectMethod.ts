import { seed } from './a'
export const s = seed()
export const list: any[] = []
const o = { add() { list.push(s) } }
o.add()
