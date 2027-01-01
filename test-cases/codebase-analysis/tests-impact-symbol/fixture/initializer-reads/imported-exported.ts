import { seed } from './a'
import { append } from './append'
export const s = seed()
export const list: unknown[] = []
export const n = append(list, s)
