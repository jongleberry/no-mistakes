import { read } from 'db'
type Region = 'r1' | 'r2' | 'r3' | 'r4' | 'r5' | 'r6' | 'r7' | 'r8' | 'r9' | 'r10' | 'r11' | 'r12' | 'r13' | 'r14' | 'r15' | 'r16' | 'r17'
declare function log(value: string): void
declare function current(): string
function selectSql(table: string, region: Region) {
  log(region)
  return `SELECT id FROM ${table}`
}
export function called(region: Region) {
  return read(selectSql(current(), region))
}
export function inline(admin: boolean, region: Region) {
  return read(selectSql(admin ? 'cats' : 'dogs', region))
}
export function open(table: string, region: Region) {
  return read(selectSql(table, region))
}
