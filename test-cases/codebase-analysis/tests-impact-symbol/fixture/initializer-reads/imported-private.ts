import { seed } from './a'
import { append } from './append'
export const s = seed()
export const list: unknown[] = []
const _ = append(list, s)
