import { run } from './b'
const value = run()
export const other = 0
export function read() { return value }
export { value as alias }
