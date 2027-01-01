import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
class Q { static add() { return list.push(s) } }
export enum E { N = (Q.add(), 1) }
