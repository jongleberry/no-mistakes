import { seed } from './a'
export const s = seed()
export const list: any[] = []
;[1].forEach(() => { class Q { add() { list.push(s) } }; new Q().add() })
