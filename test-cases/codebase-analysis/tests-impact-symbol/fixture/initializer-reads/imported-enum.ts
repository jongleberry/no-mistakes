import { seed } from './a'
import { append } from './append'
export const s = seed()
export const list: unknown[] = []
export enum E { N = (append(list, s), 1) }
