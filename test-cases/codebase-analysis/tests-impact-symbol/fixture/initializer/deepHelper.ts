import { seed } from './a'
export const s = seed()
export const list: any[] = []
;[1].forEach(() => { const outer = () => { const add = () => list.push(s); add() }; outer() })
