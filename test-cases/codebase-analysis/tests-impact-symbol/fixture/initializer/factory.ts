import { seed } from './a'
declare function wrap(options: { run: () => string }): unknown
const s = seed()
const item = wrap({ run: () => s.toString() })
export const items = [item]
