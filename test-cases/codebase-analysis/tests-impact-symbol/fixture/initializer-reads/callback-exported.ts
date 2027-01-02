import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
export const n = [1].forEach(() => list.push(s))
