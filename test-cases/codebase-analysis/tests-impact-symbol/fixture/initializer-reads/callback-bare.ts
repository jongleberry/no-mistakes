import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
;[1].forEach(() => list.push(s))
