import { seed } from './a'
const s = seed()
export const list: any[] = []
class C { static { list.push(s) } }
