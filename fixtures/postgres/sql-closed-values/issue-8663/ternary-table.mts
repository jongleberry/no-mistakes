import { read } from 'db'
type Region = 'r1' | 'r2' | 'r3' | 'r4' | 'r5' | 'r6' | 'r7' | 'r8' | 'r9' | 'r10' | 'r11' | 'r12' | 'r13' | 'r14' | 'r15' | 'r16' | 'r17'
declare function log(value: string): void
function selectSql(table: string, region: Region) {
  log(region)
  return `SELECT id FROM ${table}`
}
export function list(admin: boolean, region: Region) {
  const table = admin ? 'cats' : 'dogs'
  return read(selectSql(table, region))
}
