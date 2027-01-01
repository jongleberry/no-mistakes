import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
;(() => list.push(s))()
