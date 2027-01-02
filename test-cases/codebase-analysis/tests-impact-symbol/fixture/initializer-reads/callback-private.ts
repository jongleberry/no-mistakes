import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
const added = [1].forEach(() => list.push(s))
