import { seed } from './a'
const s = seed()
export const store: { value?: number } = {}
export function reset() { store.value = s.id }
class C { static { (store.value = s.id) } }
