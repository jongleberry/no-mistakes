import { read } from 'db'
type Region = 'r1' | 'r2' | 'r3' | 'r4' | 'r5' | 'r6' | 'r7' | 'r8' | 'r9' | 'r10' | 'r11' | 'r12' | 'r13' | 'r14' | 'r15' | 'r16' | 'r17'
declare function log(value: string): void
function selectSql(table: 'cats' | 'dogs', region: Region) {
  log(region)
  return `SELECT id FROM ${table}_${region}`
}
export function list(table: 'cats' | 'dogs', region: Region) {
  return read(selectSql(table, region))
}
