import { seed } from './a'
const s = seed()
export const store: { value?: number } = {}
export function reset() { store.value = s.id }
export const n = (store.value = s.id)
