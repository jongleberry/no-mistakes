import { unknown, forwarded } from './other.mts'
export const leaves = () => forwarded.flatMap(bin => [bin, bin + '_leaf'])
external(unknown)
