import { seed } from './a'
export const s = seed()
export const list: any[] = []
function add() { list.push(s) }
;[1].forEach(add)
