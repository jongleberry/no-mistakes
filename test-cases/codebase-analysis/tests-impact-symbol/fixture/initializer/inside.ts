import { seed } from './a'
const s = seed()
export const list: any[] = []
export function run() { [1].forEach(() => list.push(s)) }
