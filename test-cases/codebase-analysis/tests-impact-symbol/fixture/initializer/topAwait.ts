import { seed } from './a'
const s = seed()
export const list: any[] = []
await Promise.resolve().then(() => list.push(s))
