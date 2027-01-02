import { seed } from './a'
export const s = seed()
export const list: unknown[] = []
export enum E { N = ((() => list.push(s))(), 1) }
