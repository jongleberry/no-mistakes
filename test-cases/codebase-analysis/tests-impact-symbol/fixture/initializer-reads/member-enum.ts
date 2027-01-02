import { seed } from './a'
const s = seed()
export const store: { value?: number } = {}
export function reset() { store.value = s.id }
export enum E { N = ((store.value = s.id), 1) }
