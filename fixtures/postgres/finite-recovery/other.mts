import { bins } from './pure.mts'
import { bins as changed } from './changed.mts'
import { bins as unknown } from './unknown.mts'
import { bins as forwarded } from './forwarded.mts'
export const labels = () => bins.flatMap(bin => [bin, bin + '_leaf'])
changed.reverse()
export { unknown, forwarded }
