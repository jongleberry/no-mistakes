import { seed } from './a'
export const s = seed()
export const list: any[] = []
class Q { static add() { list.push(s) } }
Q.add()
