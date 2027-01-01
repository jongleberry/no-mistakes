import { seed } from './a'
const s = seed()
export const list: any[] = []
;[1].forEach(() => [2].forEach(() => list.push(s)))
