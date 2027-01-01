import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
class C { static n = [1].forEach(() => list.push(s)) }
