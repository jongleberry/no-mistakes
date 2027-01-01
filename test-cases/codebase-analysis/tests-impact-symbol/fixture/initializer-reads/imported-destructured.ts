import { seed } from './a'
import { append } from './append'
export const s = seed()
export const list: unknown[] = []
const [x] = [append(list, s)]
