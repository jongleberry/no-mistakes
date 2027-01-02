import { seed } from './a'
import { append } from './append'
export const s = seed()
export const list: unknown[] = []
class C { static { append(list, s) } }
